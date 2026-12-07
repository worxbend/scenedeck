//! One rule's meter evidence and its silence and clipping hysteresis.
use super::super::{audio_rule::AudioRule, sustained::Sustained};
use super::AudioSnapshot;
use crate::domain::{
    audio::{
        input::AudioInput,
        meter::{InputLevels, MeterEvidence, METER_SAMPLE_MAX_AGE},
    },
    kernel::{
        identity::{resolve, InputRef, ObsIdentified},
        observation::fresh_within,
    },
    workspace::operator_input::{resolve_input, InputIdentity},
};
use std::time::{Duration, Instant};

/// One catalog row from the last resolve. A later read reuses it only while
/// the slice is the same allocation and the row still matches the rule.
#[derive(Debug, Clone, Copy)]
struct CatalogRow {
    ptr: usize,
    len: usize,
    index: usize,
}

const SILENCE_RAISE_AFTER: Duration = Duration::from_secs(15);
const CLIPPING_RAISE_AFTER: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AudioState {
    Disabled,
    Unavailable,
    Missing,
    Monitoring,
    Muted,
}

#[derive(Debug, Clone)]
pub(super) struct Watch {
    /// Current identity. The name follows a rename; the uuid stays the rule's.
    pub(super) input: InputRef,
    /// No other rule watches the same input; fixed while the rules stay the same.
    unique_target: bool,
    pub(super) state: AudioState,
    pub(super) last_meter: Option<Instant>,
    pub(super) silence: Sustained,
    pub(super) clipping: Sustained,
    input_row: Option<CatalogRow>,
    audio_row: Option<CatalogRow>,
    /// Input catalog that last resolved to missing, so a steady catalog is not scanned again.
    missing_inputs: Option<(usize, usize)>,
    /// Audio list that last had no row for the resolved input.
    missing_audio: Option<(usize, usize)>,
}
impl Watch {
    pub(super) fn new(rule: &AudioRule, rules: &[AudioRule]) -> Self {
        let watching = rules
            .iter()
            .filter(|other| {
                rule.target
                    .matches(&other.target.name, other.target.uuid.as_deref())
            })
            .count();
        Self {
            input: InputRef {
                name: rule.target.name.clone(),
                uuid: rule.target.uuid.clone(),
            },
            unique_target: watching == 1,
            state: AudioState::Unavailable,
            last_meter: None,
            silence: Sustained::new(METER_SAMPLE_MAX_AGE, SILENCE_RAISE_AFTER),
            clipping: Sustained::new(METER_SAMPLE_MAX_AGE, CLIPPING_RAISE_AFTER),
            input_row: None,
            audio_row: None,
            missing_inputs: None,
            missing_audio: None,
        }
    }
    fn unavailable(&mut self, state: AudioState) {
        self.state = state;
        self.silence.unavailable();
        self.clipping.unavailable();
    }
    pub(super) fn observe(
        &mut self,
        rule: &AudioRule,
        data: &AudioSnapshot<'_>,
        started: Option<Instant>,
        now: Instant,
    ) {
        match self.reading(rule, data, started, now) {
            Ok((muted, levels, at)) => self.record(rule, muted, levels, at),
            Err(state) => self.unavailable(state),
        }
    }
    /// The rule's mute state and fresh meter reading, or the state that explains
    /// why there is none. A resolved input's current name replaces the old one.
    fn reading<'a>(
        &mut self,
        rule: &AudioRule,
        data: &AudioSnapshot<'a>,
        started: Option<Instant>,
        now: Instant,
    ) -> Result<(bool, &'a InputLevels, Instant), AudioState> {
        if !rule.enabled || (!rule.silence && !rule.clipping) {
            return Err(AudioState::Disabled);
        }
        if !self.unique_target {
            return Err(AudioState::Unavailable);
        }
        let inputs = data.inputs.ok_or(AudioState::Unavailable)?;
        let input = self.input_row(inputs, rule)?;
        if self.input.name != input.target.name {
            self.input.name.clone_from(&input.target.name);
        }
        let audio = self.audio_row(data.audio, input)?;
        let reading = data
            .levels
            .trusted(&input.target.name, MeterEvidence::PostAndPreFader)
            .filter(|(_, at)| {
                started.is_some_and(|start| *at >= start)
                    && fresh_within(*at, now, METER_SAMPLE_MAX_AGE)
            });
        let Some((levels, at)) = reading else {
            return Err(AudioState::Unavailable);
        };
        Ok((audio.muted, levels, at))
    }
    /// The rule's input, resolved again only when this catalog is new or the cached row no longer matches.
    fn input_row<'a>(
        &mut self,
        inputs: &'a [InputIdentity],
        rule: &AudioRule,
    ) -> Result<&'a InputIdentity, AudioState> {
        if let Some(row) = cached_row(self.input_row, inputs) {
            if rule
                .target
                .matches(row.obs_name(), row.obs_uuid().map(|uuid| &**uuid))
            {
                return Ok(row);
            }
        }
        if self.missing_inputs == Some(slice_identity(inputs)) {
            return Err(AudioState::Missing);
        }
        self.input_row = None;
        self.audio_row = None;
        self.missing_inputs = None;
        self.missing_audio = None;
        let Some(row) = resolve_input(inputs, &rule.target) else {
            self.missing_inputs = Some(slice_identity(inputs));
            return Err(AudioState::Missing);
        };
        self.input_row = catalog_row(inputs, row);
        Ok(row)
    }
    /// The input's audio row. Mute is read from the row every time; resolve runs only when the list changes.
    fn audio_row<'a>(
        &mut self,
        audio: &'a [AudioInput],
        input: &InputIdentity,
    ) -> Result<&'a AudioInput, AudioState> {
        if let Some(row) = cached_row(self.audio_row, audio) {
            if input
                .target
                .matches(row.obs_name(), row.obs_uuid().map(|uuid| &**uuid))
            {
                return Ok(row);
            }
        }
        if self.missing_audio == Some(slice_identity(audio)) {
            return Err(AudioState::Unavailable);
        }
        self.audio_row = None;
        self.missing_audio = None;
        let Some(row) = resolve(audio, &input.target).unique() else {
            self.missing_audio = Some(slice_identity(audio));
            return Err(AudioState::Unavailable);
        };
        self.audio_row = catalog_row(audio, row);
        Ok(row)
    }
    /// A repeated receipt time is not new evidence for failure or recovery.
    fn record(&mut self, rule: &AudioRule, muted: bool, levels: &InputLevels, at: Instant) {
        if self.last_meter.is_some_and(|last| at <= last) {
            return;
        }
        self.last_meter = Some(at);
        self.state = if muted {
            AudioState::Muted
        } else {
            AudioState::Monitoring
        };
        self.silence
            .observe(Some(rule.silence && (muted || !levels.has_signal())), at);
        self.clipping
            .observe(Some(rule.clipping && !muted && levels.is_clipping()), at);
    }
}

fn slice_identity<T>(rows: &[T]) -> (usize, usize) {
    (rows.as_ptr().addr(), rows.len())
}

fn cached_row<T>(cached: Option<CatalogRow>, rows: &[T]) -> Option<&T> {
    let cached = cached?;
    if cached.ptr != rows.as_ptr().addr() || cached.len != rows.len() {
        return None;
    }
    rows.get(cached.index)
}

fn catalog_row<T>(rows: &[T], row: &T) -> Option<CatalogRow> {
    let index = rows.iter().position(|item| std::ptr::eq(item, row))?;
    Some(CatalogRow {
        ptr: rows.as_ptr().addr(),
        len: rows.len(),
        index,
    })
}

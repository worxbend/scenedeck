//! One rule's meter evidence and its silence and clipping hysteresis.
use super::super::{audio_rule::AudioRule, sustained::Sustained};
use super::AudioSnapshot;
use crate::domain::{
    audio::meter::{InputLevels, MeterEvidence, METER_SAMPLE_MAX_AGE},
    kernel::{
        identity::{resolve, InputRef},
        observation::fresh_within,
    },
    workspace::operator_input::resolve_input,
};
use std::time::{Duration, Instant};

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
        let input = resolve_input(inputs, &rule.target).ok_or(AudioState::Missing)?;
        if self.input.name != input.target.name {
            self.input.name.clone_from(&input.target.name);
        }
        let audio = resolve(data.audio, &input.target).unique();
        let reading = data
            .levels
            .trusted(&input.target.name, MeterEvidence::PostAndPreFader)
            .filter(|(_, at)| {
                started.is_some_and(|start| *at >= start)
                    && fresh_within(*at, now, METER_SAMPLE_MAX_AGE)
            });
        let (Some(audio), Some((levels, at))) = (audio, reading) else {
            return Err(AudioState::Unavailable);
        };
        Ok((audio.muted, levels, at))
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

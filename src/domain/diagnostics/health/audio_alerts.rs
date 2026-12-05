//! Selected-input expectations: fresh observations are required for both failure and recovery.
use super::{audio_rule::AudioRule, sustained::Sustained, Alert, AlertKind};
use crate::domain::{
    audio::{
        input::AudioInput,
        meter::{InputLevelSnapshot, InputLevels, MeterEvidence, METER_SAMPLE_MAX_AGE},
    },
    kernel::{identity::resolve, observation::fresh_within},
    revision::Generation,
    workspace::operator_input::{resolve_input, InputIdentity},
};
use std::time::{Duration, Instant};

/// Without a new meter reading, time alone can still retire stale evidence.
const REEVALUATE_AFTER: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AudioState {
    Disabled,
    Unavailable,
    Missing,
    Monitoring,
    Muted,
}

pub(crate) struct AudioSnapshot<'a> {
    pub(crate) inputs: Option<&'a [InputIdentity]>,
    pub(crate) audio: &'a [AudioInput],
    pub(crate) levels: &'a InputLevelSnapshot,
}

#[derive(Debug, Clone)]
struct Watch {
    name: String,
    /// No other rule watches the same input; fixed while the rules stay the same.
    unique_target: bool,
    state: AudioState,
    last_meter: Option<Instant>,
    silence: Sustained,
    clipping: Sustained,
}
impl Watch {
    fn new(rule: &AudioRule, rules: &[AudioRule]) -> Self {
        let watching = rules
            .iter()
            .filter(|other| {
                rule.target
                    .matches(&other.target.name, other.target.uuid.as_deref())
            })
            .count();
        Self {
            name: rule.target.name.clone(),
            unique_target: watching == 1,
            state: AudioState::Unavailable,
            last_meter: None,
            silence: Sustained::new(METER_SAMPLE_MAX_AGE, Duration::from_secs(15)),
            clipping: Sustained::new(METER_SAMPLE_MAX_AGE, Duration::from_secs(1)),
        }
    }
    fn unavailable(&mut self, state: AudioState) {
        self.state = state;
        self.silence.unavailable();
        self.clipping.unavailable();
    }
    fn observe(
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
        if self.name != input.target.name {
            self.name.clone_from(&input.target.name);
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
        self.clipping.observe(
            Some(
                rule.clipping && !muted && levels.channels.iter().any(|ch| ch.input_peak_db >= 0.0),
            ),
            at,
        );
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct AudioAlerts {
    scope: Option<(u64, u64)>,
    rules: Vec<AudioRule>,
    started: Option<Instant>,
    watches: Vec<Watch>,
    /// Meter sequence and time of the last evaluation.
    evaluated: Option<(Generation, Instant)>,
}
impl AudioAlerts {
    pub(crate) fn observe(
        &mut self,
        scope: Option<(u64, u64)>,
        rules: &[AudioRule],
        data: AudioSnapshot<'_>,
        now: Instant,
    ) {
        let rules = if scope.is_some() { rules } else { &[] };
        if self.scope != scope || self.rules != rules {
            self.scope = scope;
            self.rules = rules.to_vec();
            self.started = Some(now);
            self.watches = rules.iter().map(|rule| Watch::new(rule, rules)).collect();
            self.evaluated = None;
        }
        let sequence = data.levels.sequence();
        if self.evaluated_recently(sequence, now) {
            return;
        }
        self.evaluated = Some((sequence, now));
        for (rule, watch) in rules.iter().zip(&mut self.watches) {
            watch.observe(rule, &data, self.started, now);
        }
    }
    /// The event-pump tick outpaces OBS meters, so a tick without a new
    /// reading only re-evaluates once enough time has passed to matter.
    fn evaluated_recently(&self, sequence: Generation, now: Instant) -> bool {
        self.evaluated.is_some_and(|(seen, at)| {
            seen == sequence && now.saturating_duration_since(at) < REEVALUATE_AFTER
        })
    }
    pub(crate) fn name(&self, index: usize) -> String {
        self.watches
            .get(index)
            .map(|watch| watch.name.clone())
            .unwrap_or_default()
    }
    pub(crate) fn states(&self, now: Instant) -> Vec<(String, AudioState)> {
        self.watches
            .iter()
            .map(|watch| {
                let state = if matches!(watch.state, AudioState::Monitoring | AudioState::Muted)
                    && watch
                        .last_meter
                        .is_none_or(|at| !fresh_within(at, now, METER_SAMPLE_MAX_AGE))
                {
                    AudioState::Unavailable
                } else {
                    watch.state
                };
                (watch.name.clone(), state)
            })
            .collect()
    }
    pub(super) fn alerts(&self, now: Instant) -> Vec<Alert> {
        self.watches
            .iter()
            .enumerate()
            .flat_map(|(index, watch)| {
                [
                    (AlertKind::AudioSilence(index), watch.silence.phase(now)),
                    (AlertKind::AudioClipping(index), watch.clipping.phase(now)),
                ]
            })
            .filter_map(|(kind, phase)| {
                phase.map(|phase| Alert {
                    kind,
                    phase,
                    event_id: None,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;

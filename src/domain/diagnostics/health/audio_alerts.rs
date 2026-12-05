//! Selected-input expectations: fresh observations are required for both failure and recovery.
mod watch;

pub(crate) use watch::AudioState;

use super::{audio_rule::AudioRule, Alert, AlertKind, AudioAlert};
use crate::domain::{
    audio::{
        input::AudioInput,
        meter::{InputLevelSnapshot, METER_SAMPLE_MAX_AGE},
    },
    kernel::observation::fresh_within,
    revision::Generation,
    workspace::operator_input::InputIdentity,
};
use std::time::{Duration, Instant};
use watch::Watch;

/// Without a new meter reading, time alone can still retire stale evidence.
const REEVALUATE_AFTER: Duration = Duration::from_millis(250);

pub(crate) struct AudioSnapshot<'a> {
    pub(crate) inputs: Option<&'a [InputIdentity]>,
    pub(crate) audio: &'a [AudioInput],
    pub(crate) levels: &'a InputLevelSnapshot,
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
                (watch.input.name.clone(), state)
            })
            .collect()
    }
    pub(super) fn alerts(&self, now: Instant) -> Vec<Alert> {
        self.watches
            .iter()
            .flat_map(|watch| {
                let input = watch.input.clone();
                [
                    (
                        AlertKind::Audio(AudioAlert::Silence(input.clone())),
                        watch.silence.phase(now),
                    ),
                    (
                        AlertKind::Audio(AudioAlert::Clipping(input)),
                        watch.clipping.phase(now),
                    ),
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

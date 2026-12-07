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

pub(super) struct AudioSnapshot<'a> {
    pub(crate) inputs: Option<&'a [InputIdentity]>,
    pub(crate) audio: &'a [AudioInput],
    pub(crate) levels: &'a InputLevelSnapshot,
}

#[derive(Debug, Clone, Default)]
pub(super) struct AudioAlerts {
    scope: Option<(u64, u64)>,
    rules: Vec<AudioRule>,
    started: Option<Instant>,
    watches: Vec<Watch>,
    /// Meter sequence and time of the last evaluation.
    evaluated: Option<(Generation, Instant)>,
}
impl AudioAlerts {
    /// `true` when this call recorded evidence. A repeated meter sequence inside the quiet window does not.
    pub(crate) fn observe(
        &mut self,
        scope: Option<(u64, u64)>,
        rules: &[AudioRule],
        data: AudioSnapshot<'_>,
        now: Instant,
    ) -> bool {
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
            return false;
        }
        self.evaluated = Some((sequence, now));
        for (rule, watch) in rules.iter().zip(&mut self.watches) {
            watch.observe(rule, &data, self.started, now);
        }
        true
    }
    /// The event-pump tick outpaces OBS meters, so a tick without a new
    /// reading only re-evaluates once enough time has passed to matter.
    fn evaluated_recently(&self, sequence: Generation, now: Instant) -> bool {
        self.evaluated.is_some_and(|(seen, at)| {
            seen == sequence && now.saturating_duration_since(at) < REEVALUATE_AFTER
        })
    }
    pub(crate) fn states(&self, now: Instant) -> Vec<(&str, AudioState)> {
        self.watches
            .iter()
            .map(|watch| {
                let stale = watch
                    .last_meter
                    .is_none_or(|at| !fresh_within(at, now, METER_SAMPLE_MAX_AGE));
                // Only a live watch expires. A new state has to pick an arm.
                let state = match watch.state {
                    AudioState::Monitoring | AudioState::Muted if stale => AudioState::Unavailable,
                    AudioState::Disabled
                    | AudioState::Unavailable
                    | AudioState::Missing
                    | AudioState::Monitoring
                    | AudioState::Muted => watch.state,
                };
                (watch.input.name.as_str(), state)
            })
            .collect()
    }
    pub(super) fn alerts(&self, now: Instant) -> Vec<Alert> {
        let mut alerts = Vec::new();
        for watch in &self.watches {
            if let Some(phase) = watch.silence.phase(now) {
                alerts.push(Alert {
                    kind: AlertKind::Audio(AudioAlert::Silence(watch.input.clone())),
                    phase,
                    event_id: None,
                });
            }
            if let Some(phase) = watch.clipping.phase(now) {
                alerts.push(Alert {
                    kind: AlertKind::Audio(AudioAlert::Clipping(watch.input.clone())),
                    phase,
                    event_id: None,
                });
            }
        }
        alerts
    }
    /// When a raised or clearing watch next becomes unobserved, if that instant is still ahead.
    pub(super) fn next_phase_change(&self, now: Instant) -> Option<Instant> {
        self.watches.iter().fold(None, |earliest, watch| {
            let boundary = super::sustained::earlier(
                watch.silence.phase_boundary(now),
                watch.clipping.phase_boundary(now),
            );
            super::sustained::earlier(earliest, boundary)
        })
    }
}

#[cfg(test)]
mod tests;

//! Sustained incidents from recent OBS observations, never cumulative totals alone.
mod alert;
mod audio_alerts;
pub(crate) mod audio_rule;
mod output_alerts;
pub(crate) mod stats_alerts;
mod sustained;

pub(crate) use alert::{Alert, AlertKind, AlertPhase, AudioAlert, OutputAlert, StatsAlert};
pub(crate) use audio_alerts::AudioState;

use std::time::Instant;

use crate::domain::{
    diagnostics::observation::{ObsStats, StreamHealth},
    outputs::output::{OutputKind, OutputRunState, OutputStatus},
};

use audio_alerts::AudioAlerts;
use output_alerts::OutputAlerts;
use stats_alerts::{StatsAlerts, StatsObservation};

/// Whether an output was observed working. Unknown is not idle: a missed
/// read must not clear an incident or skip a check that only a known-idle
/// output may skip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Activity {
    /// No agreeing observation yet, or the status flag and lifecycle disagree.
    #[default]
    Unknown,
    /// Observed stopped.
    Idle,
    /// Observed running, paused, stopping, or reconnecting.
    Active,
}

impl Activity {
    /// What one output status says. `Starting` stays unknown: a start that
    /// has not reached a running state is not evidence the output is up.
    pub(crate) const fn of(status: &OutputStatus) -> Self {
        match status.state {
            OutputRunState::Inactive if !status.active => Self::Idle,
            OutputRunState::Active
            | OutputRunState::Paused
            | OutputRunState::Stopping
            | OutputRunState::Reconnecting
                if status.active =>
            {
                Self::Active
            }
            _ => Self::Unknown,
        }
    }

    pub(crate) const fn is_active(self) -> bool {
        matches!(self, Self::Active)
    }

    pub(crate) const fn is_idle(self) -> bool {
        matches!(self, Self::Idle)
    }

    /// Test-only. True when no agreeing observation has been recorded.
    #[cfg(test)]
    pub(crate) const fn is_unknown(self) -> bool {
        matches!(self, Self::Unknown)
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct HealthMonitor {
    audio: AudioAlerts,
    stats: StatsAlerts,
    outputs: OutputAlerts,
}
impl HealthMonitor {
    pub(crate) fn connection_requested(&mut self) {
        self.outputs.connection_requested();
    }
    pub(crate) fn connected(&mut self) {
        self.audio = Default::default();
        self.stats.clear();
        self.outputs.connected();
    }
    pub(crate) fn disconnected(&mut self) {
        self.audio = Default::default();
        self.stats.clear();
        self.outputs.disconnected();
    }
    /// Called only after the controller admits an output command, not on a click.
    pub(crate) fn output_pending(&mut self, kind: OutputKind, status: &OutputStatus, at: Instant) {
        self.outputs.pending(kind, status, at);
    }
    pub(crate) fn output_failed(&mut self, kind: OutputKind, uncertain: bool) {
        if uncertain {
            self.outputs.unobserved(kind);
        } else {
            self.outputs.clear_expected_stop(kind);
        }
    }
    pub(crate) fn output_activity(&self, kind: OutputKind) -> Activity {
        self.outputs.activity(kind)
    }
    pub(crate) fn output_unobserved(&mut self, kind: OutputKind) {
        self.outputs.unobserved(kind);
    }
    /// Only actual output observations may establish a stopped-output incident.
    pub(crate) fn observe_output(&mut self, kind: OutputKind, status: &OutputStatus, at: Instant) {
        let was_running = self.outputs.seen_active(kind);
        self.outputs.observe(kind, status, at);
        if self.outputs.seen_active(kind) != was_running {
            self.stats.invalidate_baseline(kind);
        }
    }
    /// A stale UI callback cannot acknowledge a different, newer incident.
    pub(crate) fn acknowledge(&mut self, alert: Alert) {
        self.outputs.acknowledge(alert);
    }
    /// A statistics sample read under the output activity this monitor observed.
    pub(crate) fn stats_observation(
        &self,
        stats: ObsStats,
        stream: Option<StreamHealth>,
        at: Instant,
    ) -> StatsObservation {
        let recording = self.output_activity(OutputKind::Record);
        let streaming = self.output_activity(OutputKind::Stream);
        let encoding = match (recording, streaming) {
            (Activity::Active, _) | (_, Activity::Active) => Activity::Active,
            (Activity::Idle, Activity::Idle) => Activity::Idle,
            _ => Activity::Unknown,
        };
        StatsObservation {
            stats,
            stream,
            recording,
            encoding,
            at,
        }
    }
    pub(crate) fn observe_stats(&mut self, observation: StatsObservation, now: Instant) {
        self.stats.observe(observation, now);
    }
    /// Meter evidence enters with the snapshot pieces. Callers cannot replace
    /// the audio monitor or skip the reset `connected` and `disconnected` do.
    pub(crate) fn observe_audio(
        &mut self,
        scope: Option<(u64, u64)>,
        rules: &[audio_rule::AudioRule],
        inputs: Option<&[crate::domain::workspace::operator_input::InputIdentity]>,
        audio: &[crate::domain::audio::input::AudioInput],
        levels: &crate::domain::audio::meter::InputLevelSnapshot,
        now: Instant,
    ) {
        self.audio.observe(
            scope,
            rules,
            audio_alerts::AudioSnapshot {
                inputs,
                audio,
                levels,
            },
            now,
        );
    }
    pub(crate) fn audio_states(&self, now: Instant) -> Vec<(&str, AudioState)> {
        self.audio.states(now)
    }
    pub(crate) fn clear_samples(&mut self) {
        self.stats.clear();
    }
    pub(crate) fn alerts(&self, now: Instant) -> Vec<Alert> {
        let mut alerts: Vec<_> = self.stats.alerts(now).collect();
        alerts.extend(self.outputs.alerts());
        alerts.extend(self.audio.alerts(now));
        alerts.sort_by(|left, right| left.kind.cmp(&right.kind));
        alerts
    }
}

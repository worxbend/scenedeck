//! Sustained incidents from recent OBS observations, never cumulative totals alone.
mod alert;
pub(crate) mod audio_alerts;
pub(crate) mod audio_rule;
mod output_alerts;
pub(crate) mod stats_alerts;
mod sustained;

pub(crate) use alert::{Alert, AlertKind, AlertPhase, AudioAlert, OutputAlert, StatsAlert};

use crate::domain::{
    diagnostics::observation::{ObsStats, StreamHealth},
    outputs::output::{OutputKind, OutputStatus},
};
use audio_alerts::AudioAlerts;
use output_alerts::OutputAlerts;
use stats_alerts::{StatsAlerts, StatsObservation};
use std::time::Instant;

#[derive(Debug, Clone, Default)]
pub(crate) struct HealthMonitor {
    pub(crate) audio: AudioAlerts,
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
        self.outputs.failed(kind, uncertain);
    }
    pub(crate) fn output_activity(&self, kind: OutputKind) -> Option<bool> {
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
            (Some(true), _) | (_, Some(true)) => Some(true),
            (Some(false), Some(false)) => Some(false),
            _ => None,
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

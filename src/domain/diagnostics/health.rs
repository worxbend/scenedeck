//! Sustained incidents from recent OBS observations, never cumulative totals alone.
pub(crate) mod audio_alerts;
mod output_alerts;
pub(crate) mod stats_alerts;
mod sustained;

use crate::domain::{
    outputs::{output::OutputKind, per_output::PerOutput},
    reporting::stats::{ObsStats, StreamHealth},
};
use stats_alerts::{StatsAlerts, StatsObservation};
use std::{collections::BTreeMap, time::Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum AlertKind {
    ConnectionLost,
    StreamStopped,
    RecordStopped,
    NetworkDrops,
    RenderOverload,
    EncoderOverload,
    LowDisk,
    AudioSilence(usize),
    AudioClipping(usize),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AlertPhase {
    Active,
    Recovering,
    Unobserved,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Alert {
    pub event_id: Option<u64>,
    pub kind: AlertKind,
    pub phase: AlertPhase,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct HealthMonitor {
    pub audio: audio_alerts::AudioAlerts,
    was_connected: bool,
    expected_disconnect: bool,
    outputs: PerOutput<output_alerts::OutputWatch>,
    next_event: u64,
    events: BTreeMap<AlertKind, u64>,
    stats: StatsAlerts,
}
impl HealthMonitor {
    /// A statistics sample read under the output activity this monitor observed.
    pub fn stats_observation(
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
    pub fn observe_stats(&mut self, observation: StatsObservation, now: Instant) {
        self.stats.observe(observation, now);
    }
    pub fn clear_samples(&mut self) {
        self.stats.clear();
    }
    pub fn alerts(&self, now: Instant) -> Vec<Alert> {
        let mut alerts: Vec<_> = self.stats.alerts(now).collect();
        alerts.extend(self.events.iter().map(|(kind, id)| Alert {
            kind: *kind,
            phase: AlertPhase::Active,
            event_id: Some(*id),
        }));
        alerts.extend(self.audio.alerts(now));
        alerts.sort_by_key(|alert| alert.kind);
        alerts
    }
}

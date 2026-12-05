//! Sustained incidents from recent OBS observations, never cumulative totals alone.
pub(crate) mod audio_alerts;
pub(crate) mod audio_rule;
mod output_alerts;
pub(crate) mod stats_alerts;
mod sustained;

use crate::domain::{
    outputs::output::{OutputKind, OutputStatus},
    reporting::{
        session_report::{HealthAlertKind, HealthPhase},
        stats::{ObsStats, StreamHealth},
    },
};
use audio_alerts::AudioAlerts;
use output_alerts::OutputAlerts;
use stats_alerts::{StatsAlerts, StatsObservation};
use std::time::Instant;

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

impl AlertKind {
    /// The audio input an audio alert names, as an index into `AudioAlerts`.
    pub const fn audio_index(self) -> Option<usize> {
        match self {
            Self::AudioSilence(index) | Self::AudioClipping(index) => Some(index),
            Self::ConnectionLost
            | Self::StreamStopped
            | Self::RecordStopped
            | Self::NetworkDrops
            | Self::RenderOverload
            | Self::EncoderOverload
            | Self::LowDisk => None,
        }
    }
}

impl From<AlertKind> for HealthAlertKind {
    fn from(kind: AlertKind) -> Self {
        match kind {
            AlertKind::ConnectionLost => Self::ConnectionLost,
            AlertKind::StreamStopped => Self::StreamStopped,
            AlertKind::RecordStopped => Self::RecordStopped,
            AlertKind::NetworkDrops => Self::NetworkDrops,
            AlertKind::RenderOverload => Self::RenderOverload,
            AlertKind::EncoderOverload => Self::EncoderOverload,
            AlertKind::LowDisk => Self::LowDisk,
            AlertKind::AudioSilence(_) => Self::AudioSilence,
            AlertKind::AudioClipping(_) => Self::AudioClipping,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AlertPhase {
    Active,
    Recovering,
    Unobserved,
}

impl From<AlertPhase> for HealthPhase {
    fn from(phase: AlertPhase) -> Self {
        match phase {
            AlertPhase::Active => Self::Active,
            AlertPhase::Recovering => Self::Recovering,
            AlertPhase::Unobserved => Self::Unobserved,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Alert {
    pub event_id: Option<u64>,
    pub kind: AlertKind,
    pub phase: AlertPhase,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct HealthMonitor {
    pub audio: AudioAlerts,
    stats: StatsAlerts,
    outputs: OutputAlerts,
}
impl HealthMonitor {
    pub fn connection_requested(&mut self) {
        self.outputs.connection_requested();
    }
    pub fn connected(&mut self) {
        self.audio = Default::default();
        self.stats.clear();
        self.outputs.connected();
    }
    pub fn disconnected(&mut self) {
        self.audio = Default::default();
        self.stats.clear();
        self.outputs.disconnected();
    }
    /// Called only after the controller admits an output command, not on a click.
    pub fn output_pending(&mut self, kind: OutputKind, status: &OutputStatus, at: Instant) {
        self.outputs.pending(kind, status, at);
    }
    pub fn output_failed(&mut self, kind: OutputKind, uncertain: bool) {
        self.outputs.failed(kind, uncertain);
    }
    pub fn output_activity(&self, kind: OutputKind) -> Option<bool> {
        self.outputs.activity(kind)
    }
    pub fn output_unobserved(&mut self, kind: OutputKind) {
        self.outputs.unobserved(kind);
    }
    /// Only actual output observations may establish a stopped-output incident.
    pub fn observe_output(&mut self, kind: OutputKind, status: &OutputStatus, at: Instant) {
        let was_running = self.outputs.seen_active(kind);
        self.outputs.observe(kind, status, at);
        if self.outputs.seen_active(kind) != was_running {
            self.stats.invalidate_baseline(kind);
        }
    }
    /// A stale UI callback cannot acknowledge a different, newer incident.
    pub fn acknowledge(&mut self, alert: Alert) {
        self.outputs.acknowledge(alert);
    }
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
        alerts.extend(self.outputs.alerts());
        alerts.extend(self.audio.alerts(now));
        alerts.sort_by_key(|alert| alert.kind);
        alerts
    }
}

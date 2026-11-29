//! Sustained incidents from recent OBS observations, never cumulative totals alone.
pub(crate) mod audio_alerts;
mod output_alerts;
pub(crate) mod stats_alerts;
mod sustained;

use crate::domain::outputs::per_output::PerOutput;
use std::{collections::BTreeMap, time::Instant};
use sustained::Sustained;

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
    previous: Option<stats_alerts::StatsObservation>,
    conditions: BTreeMap<AlertKind, Sustained>,
}
impl HealthMonitor {
    pub fn alerts(&self, now: Instant) -> Vec<Alert> {
        let mut alerts: Vec<_> = self
            .conditions
            .iter()
            .filter_map(|(kind, condition)| {
                condition.phase(now).map(|phase| Alert {
                    kind: *kind,
                    phase,
                    event_id: None,
                })
            })
            .collect();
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

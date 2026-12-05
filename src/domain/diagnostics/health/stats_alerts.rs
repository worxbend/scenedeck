//! Rendering, encoding, network and disk conditions sampled from OBS statistics.
use super::{sustained::Sustained, Alert, AlertKind, StatsAlert};
use crate::domain::{
    diagnostics::observation::{ObsStats, StreamHealth, LOW_DISK_FLOOR_MIB, STATS_SAMPLE_MAX_AGE},
    kernel::observation::fresh_within,
    outputs::output::OutputKind,
};
use std::{collections::BTreeMap, time::Instant};

/// Share of frames skipped between two samples that raises an alert. The
/// Stats page judges the cumulative share instead (`diagnostics::stats_severity`).
const SKIPPED_RATIO: f64 = 0.01;

fn fresh(at: Instant, now: Instant) -> bool {
    fresh_within(at, now, STATS_SAMPLE_MAX_AGE)
}
fn skipped(current: (u32, u32), previous: (u32, u32)) -> Option<bool> {
    let (missed, total) = (
        current.0.checked_sub(previous.0)?,
        current.1.checked_sub(previous.1)?,
    );
    if current.0 > current.1 || previous.0 > previous.1 || total == 0 || missed > total {
        return None;
    }
    Some(f64::from(missed) / f64::from(total) >= SKIPPED_RATIO)
}

/// One OBS statistics sample and the output activity observed when it was read.
#[derive(Debug, Clone, Copy)]
pub(crate) struct StatsObservation {
    pub(crate) stats: ObsStats,
    pub(crate) stream: Option<StreamHealth>,
    /// Observed recording activity; only an active recording checks disk space.
    pub(crate) recording: Option<bool>,
    /// Observed encoding by any output; only a running encoder can overload.
    pub(crate) encoding: Option<bool>,
    /// Receipt time of the sample.
    pub(crate) at: Instant,
}

impl StatsObservation {
    fn conditions(&self, previous: Option<Self>) -> [(StatsAlert, Option<bool>); 4] {
        [
            (StatsAlert::NetworkDrops, self.network(previous)),
            (StatsAlert::RenderOverload, self.render(previous)),
            (StatsAlert::EncoderOverload, self.encoder(previous)),
            (StatsAlert::LowDisk, self.low_disk()),
        ]
    }
    fn render(&self, previous: Option<Self>) -> Option<bool> {
        let previous = previous?.stats;
        skipped(
            (
                self.stats.render_skipped_frames,
                self.stats.render_total_frames,
            ),
            (previous.render_skipped_frames, previous.render_total_frames),
        )
    }
    fn encoder(&self, previous: Option<Self>) -> Option<bool> {
        if self.encoding == Some(false) {
            return Some(false);
        }
        let previous = previous
            .filter(|previous| self.encoding == Some(true) && previous.encoding == Some(true))?
            .stats;
        skipped(
            (
                self.stats.output_skipped_frames,
                self.stats.output_total_frames,
            ),
            (previous.output_skipped_frames, previous.output_total_frames),
        )
    }
    fn network(&self, previous: Option<Self>) -> Option<bool> {
        let stream = self.stream?;
        if !stream.active {
            return Some(false);
        }
        let previous = previous?.stream.filter(|previous| previous.active)?;
        skipped(
            (stream.skipped_frames, stream.total_frames),
            (previous.skipped_frames, previous.total_frames),
        )
    }
    fn low_disk(&self) -> Option<bool> {
        if self.recording == Some(false) {
            return Some(false);
        }
        self.stats
            .disk_space_mb
            .filter(|_| self.recording == Some(true))
            .filter(|space| space.is_finite() && *space >= 0.0)
            .map(|space| space < LOW_DISK_FLOOR_MIB as f64)
    }
}

/// The sampled conditions and the baseline each new observation is compared with.
#[derive(Debug, Clone, Default)]
pub(super) struct StatsAlerts {
    previous: Option<StatsObservation>,
    conditions: BTreeMap<StatsAlert, Sustained>,
}

impl StatsAlerts {
    pub(super) fn observe(&mut self, observation: StatsObservation, now: Instant) {
        let at = observation.at;
        if self.previous.is_some_and(|previous| at <= previous.at) {
            return;
        }
        let previous = self.previous.filter(|previous| fresh(previous.at, at));
        let valid = fresh(at, now);
        // A stale sample is unknown evidence, but it keeps its receipt time:
        // the processing clock runs ahead of the receipt timeline, so Sustained
        // would drop the fresh samples queued behind it as out of order.
        for (kind, condition) in observation.conditions(previous) {
            self.conditions
                .entry(kind)
                .or_default()
                .observe(condition.filter(|_| valid), at);
        }
        self.previous = valid.then_some(observation);
    }
    /// An output started or stopped, so counters read before it are no baseline.
    pub(super) fn invalidate_baseline(&mut self, kind: OutputKind) {
        if let Some(previous) = &mut self.previous {
            previous.encoding = None;
            if kind == OutputKind::Stream {
                previous.stream = None;
            }
        }
    }
    pub(super) fn clear(&mut self) {
        self.previous = None;
        self.conditions.clear();
    }
    pub(super) fn alerts(&self, now: Instant) -> impl Iterator<Item = Alert> + '_ {
        self.conditions.iter().filter_map(move |(kind, condition)| {
            condition.phase(now).map(|phase| Alert {
                kind: AlertKind::Stats(*kind),
                phase,
                event_id: None,
            })
        })
    }
}

#[cfg(test)]
mod tests;

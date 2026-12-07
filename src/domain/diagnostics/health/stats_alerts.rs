//! Rendering, encoding, network and disk conditions sampled from OBS statistics.
use super::{sustained::Sustained, Activity, Alert, AlertKind, StatsAlert};
use crate::domain::{
    diagnostics::observation::{
        usable_free_mib, Counter, ObsStats, StreamHealth, LOW_DISK_FLOOR_MIB, STATS_SAMPLE_MAX_AGE,
    },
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
fn skipped(current: Counter, previous: Counter) -> Option<bool> {
    current.skipped_since(previous, SKIPPED_RATIO)
}

/// One OBS statistics sample and the output activity observed when it was read.
#[derive(Debug, Clone, Copy)]
pub(crate) struct StatsObservation {
    pub(crate) stats: ObsStats,
    pub(crate) stream: Option<StreamHealth>,
    /// Observed recording activity. Disk is checked only while this is active.
    pub(crate) recording: Activity,
    /// Observed encoding by any output. Only an active encoder can overload.
    pub(crate) encoding: Activity,
    /// Receipt time of the sample.
    pub(crate) at: Instant,
}

/// One list of every [`StatsAlert`]. The match has no wildcard, so a new
/// alert fails here until `observe` samples it.
macro_rules! each_stats_alert {
    ($($kind:ident),+ $(,)?) => {{
        let _exhaustive: fn(StatsAlert) = |kind| match kind {
            $(StatsAlert::$kind)|+ => {}
        };
        [$(StatsAlert::$kind),+]
    }};
}

fn stats_alert_kinds() -> [StatsAlert; 4] {
    each_stats_alert!(NetworkDrops, RenderOverload, EncoderOverload, LowDisk)
}

impl StatsObservation {
    fn conditions(&self, previous: Option<Self>) -> [(StatsAlert, Option<bool>); 4] {
        stats_alert_kinds().map(|kind| (kind, self.condition(kind, previous)))
    }
    fn condition(&self, kind: StatsAlert, previous: Option<Self>) -> Option<bool> {
        match kind {
            StatsAlert::NetworkDrops => self.network(previous),
            StatsAlert::RenderOverload => self.render(previous),
            StatsAlert::EncoderOverload => self.encoder(previous),
            StatsAlert::LowDisk => self.low_disk(),
        }
    }
    fn render(&self, previous: Option<Self>) -> Option<bool> {
        let previous = previous?.stats;
        skipped(
            Counter::new(
                self.stats.render_skipped_frames,
                self.stats.render_total_frames,
            ),
            Counter::new(previous.render_skipped_frames, previous.render_total_frames),
        )
    }
    fn encoder(&self, previous: Option<Self>) -> Option<bool> {
        if self.encoding.is_idle() {
            return Some(false);
        }
        let previous = previous
            .filter(|previous| self.encoding.is_active() && previous.encoding.is_active())?
            .stats;
        skipped(
            Counter::new(
                self.stats.output_skipped_frames,
                self.stats.output_total_frames,
            ),
            Counter::new(previous.output_skipped_frames, previous.output_total_frames),
        )
    }
    fn network(&self, previous: Option<Self>) -> Option<bool> {
        let stream = self.stream?;
        if !stream.active {
            return Some(false);
        }
        let previous = previous?.stream.filter(|previous| previous.active)?;
        skipped(
            Counter::new(stream.skipped_frames, stream.total_frames),
            Counter::new(previous.skipped_frames, previous.total_frames),
        )
    }
    fn low_disk(&self) -> Option<bool> {
        if self.recording.is_idle() {
            return Some(false);
        }
        self.stats
            .free_disk_mib
            .filter(|_| self.recording.is_active())
            .and_then(usable_free_mib)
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
    /// `true` when this sample was newer than the one already recorded.
    pub(super) fn observe(&mut self, observation: StatsObservation, now: Instant) -> bool {
        let at = observation.at;
        if self.previous.is_some_and(|previous| at <= previous.at) {
            return false;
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
        true
    }
    /// When a raised or clearing condition next becomes unobserved, if that instant is still ahead.
    pub(super) fn next_phase_change(&self, now: Instant) -> Option<Instant> {
        self.conditions.values().fold(None, |earliest, condition| {
            super::sustained::earlier(earliest, condition.phase_boundary(now))
        })
    }
    /// An output started or stopped, so counters read before it are no baseline.
    pub(super) fn invalidate_baseline(&mut self, kind: OutputKind) {
        if let Some(previous) = &mut self.previous {
            previous.encoding = Activity::Unknown;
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

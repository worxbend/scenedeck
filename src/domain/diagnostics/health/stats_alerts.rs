//! Rendering, encoding, network and disk conditions sampled from OBS statistics.
use super::{
    sustained::{Sustained, MAX_GAP},
    Alert, AlertKind,
};
use crate::domain::{
    kernel::observation::fresh_within,
    outputs::output::OutputKind,
    reporting::stats::{ObsStats, StreamHealth},
};
use std::{collections::BTreeMap, time::Instant};

/// Share of frames skipped between two samples that raises an alert. The
/// Stats page judges the cumulative share instead (`reporting::stats::severity`).
const SKIPPED_RATIO: f64 = 0.01;
const LOW_DISK_MIB: f64 = 1024.0;

fn fresh(at: Instant, now: Instant) -> bool {
    fresh_within(at, now, MAX_GAP)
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
    pub stats: ObsStats,
    pub stream: Option<StreamHealth>,
    /// Observed recording activity; only an active recording checks disk space.
    pub recording: Option<bool>,
    /// Observed encoding by any output; only a running encoder can overload.
    pub encoding: Option<bool>,
    /// Receipt time of the sample.
    pub at: Instant,
}

impl StatsObservation {
    fn conditions(&self, previous: Option<Self>) -> [(AlertKind, Option<bool>); 4] {
        [
            (AlertKind::NetworkDrops, self.network(previous)),
            (AlertKind::RenderOverload, self.render(previous)),
            (AlertKind::EncoderOverload, self.encoder(previous)),
            (AlertKind::LowDisk, self.low_disk()),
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
            .map(|space| space < LOW_DISK_MIB)
    }
}

/// The sampled conditions and the baseline each new observation is compared with.
#[derive(Debug, Clone, Default)]
pub(super) struct StatsAlerts {
    previous: Option<StatsObservation>,
    conditions: BTreeMap<AlertKind, Sustained>,
}

impl StatsAlerts {
    pub(super) fn observe(&mut self, observation: StatsObservation, now: Instant) {
        let at = observation.at;
        if self.previous.is_some_and(|previous| at <= previous.at) {
            return;
        }
        let previous = self.previous.filter(|previous| fresh(previous.at, at));
        let valid = fresh(at, now);
        for (kind, condition) in observation.conditions(previous) {
            let (condition, observed_at) = if valid { (condition, at) } else { (None, now) };
            self.conditions
                .entry(kind)
                .or_default()
                .observe(condition, observed_at);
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
                kind: *kind,
                phase,
                event_id: None,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        diagnostics::health::{AlertPhase, HealthMonitor},
        outputs::output::OutputStatus,
        test_support::health::{feed, raise, stats, stream},
    };
    use std::time::Duration;
    #[test]
    fn cumulative_history_and_short_bursts_do_not_create_current_incidents() {
        let start = Instant::now();
        let mut monitor = HealthMonitor::default();
        let mut stats = stats();
        let mut stream = stream();
        stats.render_skipped_frames = 500;
        stats.output_skipped_frames = 500;
        stream.skipped_frames = 500;
        for seconds in 0..=20 {
            stats.render_total_frames += 100;
            stats.output_total_frames += 100;
            stream.total_frames += 100;
            if seconds == 3 {
                stats.render_skipped_frames += 20;
                stats.output_skipped_frames += 20;
                stream.skipped_frames += 20;
            }
            feed(
                &mut monitor,
                stats,
                Some(stream),
                start + Duration::from_secs(seconds),
            );
            assert!(monitor
                .alerts(start + Duration::from_secs(seconds))
                .is_empty());
        }
    }
    #[test]
    fn sustained_incidents_remain_distinct_and_cool_down_only_on_healthy_samples() {
        for kind in [
            AlertKind::NetworkDrops,
            AlertKind::RenderOverload,
            AlertKind::EncoderOverload,
            AlertKind::LowDisk,
        ] {
            let start = Instant::now();
            let mut monitor = HealthMonitor::default();
            let (mut stats, mut stream) = raise(&mut monitor, kind, start);
            assert_eq!(
                monitor.alerts(start + Duration::from_secs(6)),
                [Alert {
                    event_id: None,
                    kind,
                    phase: AlertPhase::Active
                }]
            );
            stats.disk_space_mb = Some(4096.0);
            for seconds in 7..=17 {
                stats.render_total_frames += 100;
                stats.output_total_frames += 100;
                stream.total_frames += 100;
                feed(
                    &mut monitor,
                    stats,
                    Some(stream),
                    start + Duration::from_secs(seconds),
                );
                assert_eq!(
                    monitor.alerts(start + Duration::from_secs(seconds)),
                    if seconds == 17 {
                        vec![]
                    } else {
                        vec![Alert {
                            event_id: None,
                            kind,
                            phase: AlertPhase::Recovering,
                        }]
                    }
                );
            }
        }
    }
    #[test]
    fn gaps_missing_or_stale_reads_are_unknown_and_never_advance_recovery() {
        let start = Instant::now();
        let mut monitor = HealthMonitor::default();
        let (mut stats, stream) = raise(&mut monitor, AlertKind::NetworkDrops, start);
        assert_eq!(
            monitor.alerts(start + Duration::from_secs(12))[0].phase,
            AlertPhase::Unobserved
        );
        feed(&mut monitor, stats, None, start + Duration::from_secs(13));
        assert_eq!(
            monitor.alerts(start + Duration::from_secs(13))[0].phase,
            AlertPhase::Unobserved
        );
        for seconds in 14..=30 {
            stats.render_total_frames += 100;
            stats.output_total_frames += 100;
            let at = start + Duration::from_secs(seconds);
            monitor.observe_stats(
                StatsObservation {
                    stats,
                    stream: Some(stream),
                    recording: Some(true),
                    encoding: Some(true),
                    at,
                },
                at + Duration::from_secs(6),
            );
        }
        assert_eq!(
            monitor.alerts(start + Duration::from_secs(36))[0].phase,
            AlertPhase::Unobserved
        );
    }
    #[test]
    fn reset_or_invalid_frame_counters_do_not_look_healthy() {
        assert_eq!(skipped((2, 100), (0, 0)), Some(true));
        assert_eq!(skipped((0, 100), (0, 0)), Some(false));
        for (current, previous) in [
            ((1, 10), (50, 100)),
            ((100, 200), (1, 199)),
            ((101, 100), (0, 0)),
            ((1, 100), (0, 100)),
        ] {
            assert_eq!(skipped(current, previous), None);
        }
        let start = Instant::now();
        let mut monitor = HealthMonitor::default();
        let (mut stats, stream) = raise(&mut monitor, AlertKind::RenderOverload, start);
        stats.render_skipped_frames = 0;
        stats.render_total_frames = 1;
        feed(
            &mut monitor,
            stats,
            Some(stream),
            start + Duration::from_secs(7),
        );
        assert_eq!(
            monitor.alerts(start + Duration::from_secs(7))[0].phase,
            AlertPhase::Unobserved
        );
        monitor.clear_samples();
        assert!(monitor.alerts(start + Duration::from_secs(7)).is_empty());
        feed(
            &mut monitor,
            stats,
            Some(stream),
            start + Duration::from_secs(8),
        );
        assert!(monitor.alerts(start + Duration::from_secs(8)).is_empty());
    }
    #[test]
    fn duplicate_out_of_order_and_render_ticks_do_not_count_as_sustained_evidence() {
        let start = Instant::now();
        let mut monitor = HealthMonitor::default();
        let mut stats = stats();
        feed(&mut monitor, stats, None, start);
        stats.render_total_frames += 100;
        stats.render_skipped_frames += 10;
        feed(&mut monitor, stats, None, start + Duration::from_secs(1));
        for seconds in 2..=10 {
            feed(&mut monitor, stats, None, start + Duration::from_secs(1));
            feed(&mut monitor, stats, None, start);
            assert!(monitor
                .alerts(start + Duration::from_secs(seconds))
                .is_empty());
        }
        let at = start + Duration::from_secs(11);
        stats.render_total_frames += 100;
        stats.render_skipped_frames += 10;
        feed(&mut monitor, stats, None, at);
        assert!(monitor.alerts(at).is_empty(), "a gap restarts the baseline");
    }
    #[test]
    fn low_space_needs_recording_and_invalid_or_unknown_evidence_cannot_clear_it() {
        let start = Instant::now();
        let mut monitor = HealthMonitor::default();
        let mut stats = stats();
        stats.disk_space_mb = Some(0.0);
        for seconds in 0..=6 {
            let at = start + Duration::from_secs(seconds);
            monitor.observe_stats(
                StatsObservation {
                    stats,
                    stream: None,
                    recording: Some(false),
                    encoding: Some(false),
                    at,
                },
                at,
            );
        }
        assert!(monitor.alerts(start + Duration::from_secs(6)).is_empty());
        monitor.clear_samples();
        let (mut stats, _) = raise(&mut monitor, AlertKind::LowDisk, start);
        for (index, value) in [None, Some(f64::NAN), Some(f64::INFINITY), Some(-1.0)]
            .into_iter()
            .enumerate()
        {
            stats.disk_space_mb = value;
            let at = start + Duration::from_secs(index as u64 + 7);
            feed(&mut monitor, stats, None, at);
            assert_eq!(monitor.alerts(at)[0].phase, AlertPhase::Unobserved);
        }
        stats.disk_space_mb = Some(4096.0);
        for seconds in 11..=22 {
            let at = start + Duration::from_secs(seconds);
            monitor.observe_stats(
                StatsObservation {
                    stats,
                    stream: None,
                    recording: None,
                    encoding: None,
                    at,
                },
                at,
            );
            assert_eq!(monitor.alerts(at)[0].phase, AlertPhase::Unobserved);
        }
    }
    #[test]
    fn recurrence_interrupts_recovery_without_flickering_the_incident() {
        let start = Instant::now();
        let mut monitor = HealthMonitor::default();
        let (mut stats, stream) = raise(&mut monitor, AlertKind::LowDisk, start);
        for seconds in 7..=10 {
            stats.disk_space_mb = Some(4096.0);
            feed(
                &mut monitor,
                stats,
                Some(stream),
                start + Duration::from_secs(seconds),
            );
        }
        stats.disk_space_mb = Some(0.0);
        feed(
            &mut monitor,
            stats,
            Some(stream),
            start + Duration::from_secs(11),
        );
        assert_eq!(
            monitor.alerts(start + Duration::from_secs(11)),
            [Alert {
                event_id: None,
                kind: AlertKind::LowDisk,
                phase: AlertPhase::Active
            }]
        );
    }
    #[test]
    fn an_output_restart_drops_the_counters_read_before_it_as_a_baseline() {
        let start = Instant::now();
        let mut monitor = HealthMonitor::default();
        monitor.connected();
        monitor.observe_output(OutputKind::Stream, &OutputStatus::active(), start);
        let mut stream = stream();
        feed(&mut monitor, stats(), Some(stream), start);
        monitor.observe_output(OutputKind::Stream, &OutputStatus::inactive(), start);
        monitor.observe_output(OutputKind::Stream, &OutputStatus::active(), start);
        let mut network_drops = Vec::new();
        for seconds in 1..=7 {
            stream.total_frames += 100;
            stream.skipped_frames += 10;
            let at = start + Duration::from_secs(seconds);
            feed(&mut monitor, stats(), Some(stream), at);
            network_drops.push(
                monitor
                    .alerts(at)
                    .into_iter()
                    .any(|alert| alert.kind == AlertKind::NetworkDrops),
            );
        }
        // The first sample after the restart has no baseline, so the drops
        // are sustained from second 2 and raise only at second 7, not 6.
        assert_eq!(
            network_drops,
            [false, false, false, false, false, false, true]
        );
    }
}

//! Sampled-alert conditions fed through the health monitor with explicit `Instant`s.
use super::*;
use crate::domain::{
    diagnostics::{
        health::{Activity, AlertPhase, HealthMonitor},
        observation::Counter,
    },
    outputs::output::{OutputKind, OutputStatus},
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
        StatsAlert::NetworkDrops,
        StatsAlert::RenderOverload,
        StatsAlert::EncoderOverload,
        StatsAlert::LowDisk,
    ] {
        let start = Instant::now();
        let mut monitor = HealthMonitor::default();
        let (mut stats, mut stream) = raise(&mut monitor, kind, start);
        assert_eq!(
            monitor.alerts(start + Duration::from_secs(6)),
            [Alert {
                event_id: None,
                kind: AlertKind::Stats(kind),
                phase: AlertPhase::Active
            }]
        );
        stats.free_disk_mib = Some(4096.0);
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
                        kind: AlertKind::Stats(kind),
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
    let (mut stats, stream) = raise(&mut monitor, StatsAlert::NetworkDrops, start);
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
                recording: Activity::Active,
                encoding: Activity::Active,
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
fn a_stale_sample_does_not_shadow_fresh_samples_drained_after_it() {
    let start = Instant::now();
    let mut monitor = HealthMonitor::default();
    let mut stats = stats();
    stats.free_disk_mib = Some(0.0);
    let observe = |monitor: &mut HealthMonitor, seconds: u64, now: Instant| {
        monitor.observe_stats(
            StatsObservation {
                stats,
                stream: None,
                recording: Activity::Active,
                encoding: Activity::Active,
                at: start + Duration::from_secs(seconds),
            },
            now,
        );
    };
    // The GTK thread stalls while samples queue at seconds 1..=7; the pump
    // drains them all just after second 7, so seconds 1 and 2 are stale.
    let drained_at = start + Duration::from_secs(7) + Duration::from_millis(100);
    assert!(drained_at - start - Duration::from_secs(2) > STATS_SAMPLE_MAX_AGE);
    for seconds in 1..=7 {
        observe(&mut monitor, seconds, drained_at);
    }
    let at = start + Duration::from_secs(8);
    observe(&mut monitor, 8, at);
    assert_eq!(
        monitor.alerts(at),
        [Alert {
            event_id: None,
            kind: AlertKind::Stats(StatsAlert::LowDisk),
            phase: AlertPhase::Active
        }],
        "the fresh samples from second 3 are sustained evidence"
    );
}
#[test]
fn reset_or_invalid_frame_counters_do_not_look_healthy() {
    assert_eq!(
        skipped(Counter::new(2, 100), Counter::new(0, 0)),
        Some(true)
    );
    assert_eq!(
        skipped(Counter::new(0, 100), Counter::new(0, 0)),
        Some(false)
    );
    for (current, previous) in [
        (Counter::new(1, 10), Counter::new(50, 100)),
        (Counter::new(100, 200), Counter::new(1, 199)),
        (Counter::new(101, 100), Counter::new(0, 0)),
        (Counter::new(1, 100), Counter::new(0, 100)),
    ] {
        assert_eq!(skipped(current, previous), None);
    }
    let start = Instant::now();
    let mut monitor = HealthMonitor::default();
    let (mut stats, stream) = raise(&mut monitor, StatsAlert::RenderOverload, start);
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
    stats.free_disk_mib = Some(0.0);
    for seconds in 0..=6 {
        let at = start + Duration::from_secs(seconds);
        monitor.observe_stats(
            StatsObservation {
                stats,
                stream: None,
                recording: Activity::Idle,
                encoding: Activity::Idle,
                at,
            },
            at,
        );
    }
    assert!(monitor.alerts(start + Duration::from_secs(6)).is_empty());
    monitor.clear_samples();
    let (mut stats, _) = raise(&mut monitor, StatsAlert::LowDisk, start);
    for (index, value) in [None, Some(f64::NAN), Some(f64::INFINITY), Some(-1.0)]
        .into_iter()
        .enumerate()
    {
        stats.free_disk_mib = value;
        let at = start + Duration::from_secs(index as u64 + 7);
        feed(&mut monitor, stats, None, at);
        assert_eq!(monitor.alerts(at)[0].phase, AlertPhase::Unobserved);
    }
    stats.free_disk_mib = Some(4096.0);
    for seconds in 11..=22 {
        let at = start + Duration::from_secs(seconds);
        monitor.observe_stats(
            StatsObservation {
                stats,
                stream: None,
                recording: Activity::Unknown,
                encoding: Activity::Unknown,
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
    let (mut stats, stream) = raise(&mut monitor, StatsAlert::LowDisk, start);
    for seconds in 7..=10 {
        stats.free_disk_mib = Some(4096.0);
        feed(
            &mut monitor,
            stats,
            Some(stream),
            start + Duration::from_secs(seconds),
        );
    }
    stats.free_disk_mib = Some(0.0);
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
            kind: AlertKind::Stats(StatsAlert::LowDisk),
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
                .any(|alert| alert.kind == AlertKind::Stats(StatsAlert::NetworkDrops)),
        );
    }
    // The first sample after the restart has no baseline, so the drops
    // are sustained from second 2 and raise only at second 7, not 6.
    assert_eq!(
        network_drops,
        [false, false, false, false, false, false, true]
    );
}

#[test]
fn encoding_is_active_when_either_output_is_and_idle_only_when_both_are() {
    let start = Instant::now();
    let mut monitor = HealthMonitor::default();
    let sample = stats();
    let read = |monitor: &HealthMonitor| monitor.stats_observation(sample, None, start);
    assert_eq!(read(&monitor).encoding, Activity::Unknown);

    monitor.connected();
    monitor.observe_output(OutputKind::Record, &OutputStatus::inactive(), start);
    let record_idle = read(&monitor);
    assert_eq!(record_idle.recording, Activity::Idle);
    assert_eq!(record_idle.encoding, Activity::Unknown);

    monitor.observe_output(OutputKind::Stream, &OutputStatus::inactive(), start);
    assert_eq!(read(&monitor).encoding, Activity::Idle);

    monitor.observe_output(OutputKind::Stream, &OutputStatus::active(), start);
    let streaming = read(&monitor);
    assert_eq!(streaming.recording, Activity::Idle);
    assert_eq!(streaming.encoding, Activity::Active);

    monitor.observe_output(OutputKind::Record, &OutputStatus::active(), start);
    monitor.output_unobserved(OutputKind::Stream);
    let recording = read(&monitor);
    assert_eq!(recording.recording, Activity::Active);
    assert_eq!(recording.encoding, Activity::Active);
}

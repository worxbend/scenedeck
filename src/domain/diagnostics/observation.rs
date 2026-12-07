//! What OBS reports about its own performance (`GetStats`, `GetStreamStatus`).
//!
//! obs-websocket v5 has no server-pushed statistics event, so these snapshots
//! arrive from a poll loop that runs for as long as the OBS session is alive.
//! Health alerts judge them here; Reporting keeps their recent history.

use std::time::Duration;

/// Cadence of the session-owned statistics poll. One second matches OBS's own
/// stats dock and keeps the Stats page charts smooth without flooding the
/// WebSocket connection.
pub(crate) const STATS_POLL_INTERVAL: Duration = Duration::from_secs(1);

/// Oldest statistics sample a health alert or a preflight check still trusts:
/// five polls, so a few late replies do not read as a stalled poll.
pub(crate) const STATS_SAMPLE_MAX_AGE: Duration = STATS_POLL_INTERVAL.saturating_mul(5);

/// Free recording space, in MiB, below which the low-disk health alert raises.
/// A new preflight plan starts with the same minimum.
pub(crate) const LOW_DISK_FLOOR_MIB: u64 = 1024;

/// Free space a check may compare with a minimum.
///
/// `None` when the reading is missing, not finite, or negative. Zero is a
/// real empty volume, not a missing sample.
pub(crate) fn usable_free_mib(free_mib: f64) -> Option<f64> {
    (free_mib.is_finite() && free_mib >= 0.0).then_some(free_mib)
}

/// Frames skipped (`current`) and frames handled (`total`) since a counter
/// started. `current` is the skipped count, not which sample this is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Counter {
    pub(crate) current: u32,
    pub(crate) total: u32,
}

impl Counter {
    pub(crate) const fn new(current: u32, total: u32) -> Self {
        Self { current, total }
    }

    /// Whether the skipped share since `previous` is at least `ratio`.
    ///
    /// `None` when a counter moved backwards, skipped frames outran the
    /// frames handled, or the interval handled no frames. Those readings
    /// are not a healthy interval.
    pub(crate) fn skipped_since(self, previous: Self, ratio: f64) -> Option<bool> {
        let missed = self.current.checked_sub(previous.current)?;
        let handled = self.total.checked_sub(previous.total)?;
        if self.current > self.total
            || previous.current > previous.total
            || handled == 0
            || missed > handled
        {
            return None;
        }
        Some(f64::from(missed) / f64::from(handled) >= ratio)
    }
}

/// Snapshot of OBS-reported performance counters, refreshed on a timer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ObsStats {
    /// Free space on the OBS recording volume, in MiB; unknown is not zero.
    pub(crate) free_disk_mib: Option<f64>,
    /// OBS process CPU usage in percent, as reported by OBS itself.
    pub(crate) cpu_usage_percent: f64,
    /// Memory currently used by OBS, in megabytes.
    pub(crate) memory_usage_mb: f64,
    /// Configured video FPS from GetVideoSettings, independent of measured FPS.
    /// None means the target could not be observed or the ratio was invalid.
    pub(crate) configured_fps: Option<f64>,
    /// Current FPS being rendered by OBS.
    pub(crate) active_fps: f64,
    /// Average time in milliseconds OBS takes to render a frame.
    pub(crate) average_frame_render_time_ms: f64,
    /// Frames skipped by the render thread since OBS started.
    pub(crate) render_skipped_frames: u32,
    /// Total frames produced by the render thread since OBS started.
    pub(crate) render_total_frames: u32,
    /// Frames skipped by the output (encoder) thread since OBS started.
    pub(crate) output_skipped_frames: u32,
    /// Total frames produced by the output thread since OBS started.
    pub(crate) output_total_frames: u32,
}

impl ObsStats {
    /// Frames dropped by the output encoder, the number streamers care about most.
    pub(crate) const fn dropped_frames(&self) -> u32 {
        self.output_skipped_frames
    }

    /// Share of render-thread frames that were missed, as a `0.0..=1.0`
    /// fraction. Zero while OBS has not produced any frames yet.
    pub(crate) fn render_skipped_ratio(&self) -> f64 {
        skipped_ratio(self.render_skipped_frames, self.render_total_frames)
    }

    /// Share of output-thread frames that were skipped, as a `0.0..=1.0`
    /// fraction. Zero while OBS has not produced any frames yet.
    pub(crate) fn output_skipped_ratio(&self) -> f64 {
        skipped_ratio(self.output_skipped_frames, self.output_total_frames)
    }
}

fn skipped_ratio(skipped: u32, total: u32) -> f64 {
    if total == 0 {
        return 0.0;
    }
    f64::from(skipped) / f64::from(total)
}

/// Stream-output health from `GetStreamStatus`. Only meaningful while the
/// stream output is active; OBS reports zeroed counters otherwise.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct StreamHealth {
    /// Whether the stream output is currently active.
    pub(crate) active: bool,
    /// Whether the stream output is trying to reconnect to the ingest server.
    pub(crate) reconnecting: bool,
    /// Network congestion reported by OBS as a `0.0..=1.0` fraction.
    pub(crate) congestion: f64,
    /// Frames dropped by the stream output since it started.
    pub(crate) skipped_frames: u32,
    /// Total frames handled by the stream output since it started.
    pub(crate) total_frames: u32,
    /// Cumulative bytes sent by the stream output.
    pub(crate) bytes: u64,
}

impl StreamHealth {
    /// Share of stream-output frames that were dropped, as a `0.0..=1.0`
    /// fraction. Zero before the output has handled any frames.
    pub(crate) fn dropped_ratio(&self) -> f64 {
        skipped_ratio(self.skipped_frames, self.total_frames)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::test_support::health::{stats, stream};

    #[test]
    fn dropped_frames_reports_output_skipped_frames() {
        let stats = ObsStats {
            output_skipped_frames: 7,
            ..stats()
        };

        assert_eq!(stats.dropped_frames(), 7);
    }

    #[test]
    fn skipped_ratios_are_zero_before_any_frame_is_produced() {
        let idle = ObsStats {
            render_skipped_frames: 1,
            render_total_frames: 0,
            output_skipped_frames: 7,
            output_total_frames: 0,
            ..stats()
        };

        assert_eq!(idle.render_skipped_ratio(), 0.0);
        assert_eq!(idle.output_skipped_ratio(), 0.0);
    }

    #[test]
    fn skipped_ratios_divide_by_the_matching_total() {
        let stats = ObsStats {
            render_skipped_frames: 5,
            render_total_frames: 100,
            output_skipped_frames: 2,
            output_total_frames: 50,
            ..stats()
        };

        assert!((stats.render_skipped_ratio() - 0.05).abs() < f64::EPSILON);
        assert!((stats.output_skipped_ratio() - 0.04).abs() < f64::EPSILON);
    }

    #[test]
    fn stream_dropped_ratio_divides_skipped_by_total() {
        let health = StreamHealth {
            skipped_frames: 4,
            total_frames: 400,
            ..stream()
        };

        assert!((health.dropped_ratio() - 0.01).abs() < f64::EPSILON);
    }
}

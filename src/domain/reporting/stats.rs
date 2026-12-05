//! Recent history of OBS statistics polls.
//!
//! [`StatsHistory`] keeps the recent samples so the Stats page can draw them as
//! time series without re-querying OBS. The samples themselves are
//! Diagnostics observations.

use std::collections::VecDeque;
use std::time::Duration;

use crate::domain::diagnostics::observation::{ObsStats, StreamHealth};

/// Cadence of the session-owned statistics poll. One second matches OBS's own
/// stats dock and keeps the Stats page charts smooth without flooding the
/// WebSocket connection.
pub(crate) const STATS_POLL_INTERVAL: Duration = Duration::from_secs(1);

/// Number of samples kept for the Stats page charts. At the one-second poll
/// cadence this is two minutes of history.
pub(crate) const STATS_HISTORY_CAPACITY: usize = 120;

/// One point in the recent statistics history.
///
/// OBS reports frame counters cumulatively since the process (or output)
/// started, so the deltas are derived on insert: they are what a "frames
/// dropped right now" chart needs, and the cumulative totals cannot show.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct StatsSample {
    /// Local receive time, comparable with session activity timestamps.
    pub(crate) timestamp_unix_ms: u64,
    /// Process counters at the time of this sample.
    pub(crate) stats: ObsStats,
    /// Rolling stream bitrate derived from consecutive byte counter reads.
    pub(crate) bitrate_kbps: Option<f64>,
    /// Stream output health, when the stream status read succeeded.
    pub(crate) stream: Option<StreamHealth>,
    /// Render-thread frames missed since the previous sample.
    pub(crate) render_skipped_delta: u32,
    /// Output-thread frames skipped since the previous sample.
    pub(crate) output_skipped_delta: u32,
}

/// A metric that can be plotted as a time series from [`StatsHistory`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StatsMetric {
    /// Frames per second currently rendered by OBS.
    Fps,
    /// Average frame render time in milliseconds.
    FrameRenderTimeMs,
    /// Render-thread frames missed per poll interval.
    RenderSkippedPerInterval,
    /// Output-thread frames skipped per poll interval.
    OutputSkippedPerInterval,
}

impl StatsMetric {
    /// Extract this metric's plottable value from a sample.
    pub(crate) fn value(self, sample: &StatsSample) -> f64 {
        match self {
            Self::Fps => sample.stats.active_fps,
            Self::FrameRenderTimeMs => sample.stats.average_frame_render_time_ms,
            Self::RenderSkippedPerInterval => f64::from(sample.render_skipped_delta),
            Self::OutputSkippedPerInterval => f64::from(sample.output_skipped_delta),
        }
    }
}

/// Bounded ring buffer of recent statistics samples.
#[derive(Debug, Clone)]
pub(crate) struct StatsHistory {
    samples: VecDeque<StatsSample>,
    capacity: usize,
}

impl Default for StatsHistory {
    fn default() -> Self {
        Self::with_capacity(STATS_HISTORY_CAPACITY)
    }
}

impl StatsHistory {
    /// Create a history that keeps at most `capacity` samples. A zero capacity
    /// is treated as one so the latest sample is always retrievable.
    pub(crate) fn with_capacity(capacity: usize) -> Self {
        let capacity = capacity.max(1);
        Self {
            samples: VecDeque::with_capacity(capacity),
            capacity,
        }
    }

    /// Append a poll result received at `timestamp_unix_ms`, deriving the
    /// per-interval frame deltas against the previous sample and evicting the
    /// oldest sample once full.
    ///
    /// Counters that move backwards (OBS restarted, or the stream output was
    /// restarted) record a zero delta rather than a nonsensical spike.
    pub(crate) fn push_at(
        &mut self,
        timestamp_unix_ms: u64,
        stats: ObsStats,
        bitrate_kbps: Option<f64>,
        stream: Option<StreamHealth>,
    ) {
        let previous = self.samples.back().map(|sample| sample.stats);
        let sample = StatsSample {
            timestamp_unix_ms,
            stats,
            bitrate_kbps,
            stream,
            render_skipped_delta: previous.map_or(0, |previous| {
                stats
                    .render_skipped_frames
                    .saturating_sub(previous.render_skipped_frames)
            }),
            output_skipped_delta: previous.map_or(0, |previous| {
                stats
                    .output_skipped_frames
                    .saturating_sub(previous.output_skipped_frames)
            }),
        };

        if self.samples.len() == self.capacity {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);
    }

    /// Most recent sample, if any poll has completed.
    pub(crate) fn latest(&self) -> Option<&StatsSample> {
        self.samples.back()
    }

    /// Retained samples, oldest first.
    pub(crate) fn samples(&self) -> &VecDeque<StatsSample> {
        &self.samples
    }

    /// Oldest-to-newest values for `metric`, ready to plot.
    pub(crate) fn series(&self, metric: StatsMetric) -> Vec<f64> {
        self.samples
            .iter()
            .map(|sample| metric.value(sample))
            .collect()
    }

    /// Number of samples currently retained.
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.samples.len()
    }

    /// Whether no sample has been recorded yet.
    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    /// Drop every retained sample, e.g. when the OBS session ends.
    pub(crate) fn clear(&mut self) {
        self.samples.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stats() -> ObsStats {
        ObsStats {
            disk_space_mb: None,
            configured_fps: None,
            cpu_usage_percent: 12.5,
            memory_usage_mb: 512.0,
            active_fps: 59.9,
            average_frame_render_time_ms: 4.2,
            render_skipped_frames: 1,
            render_total_frames: 1000,
            output_skipped_frames: 7,
            output_total_frames: 999,
        }
    }

    fn health() -> StreamHealth {
        StreamHealth {
            active: true,
            reconnecting: false,
            congestion: 0.25,
            skipped_frames: 4,
            total_frames: 400,
            bytes: 1_000_000,
        }
    }

    #[test]
    fn first_sample_has_zero_deltas() {
        let mut history = StatsHistory::default();
        history.push_at(1_000, stats(), None, None);

        let sample = history.latest().expect("a sample was pushed");
        assert_eq!(sample.render_skipped_delta, 0);
        assert_eq!(sample.output_skipped_delta, 0);
    }

    #[test]
    fn deltas_are_measured_against_the_previous_sample() {
        let mut history = StatsHistory::default();
        history.push_at(1_000, stats(), None, None);
        history.push_at(
            2_000,
            ObsStats {
                render_skipped_frames: 4,
                output_skipped_frames: 10,
                ..stats()
            },
            None,
            None,
        );

        let sample = history.latest().expect("a second sample was pushed");
        assert_eq!(sample.render_skipped_delta, 3);
        assert_eq!(sample.output_skipped_delta, 3);
    }

    #[test]
    fn counter_resets_record_a_zero_delta_instead_of_underflowing() {
        let mut history = StatsHistory::default();
        history.push_at(1_000, stats(), None, None);
        history.push_at(
            2_000,
            ObsStats {
                render_skipped_frames: 0,
                output_skipped_frames: 0,
                ..stats()
            },
            None,
            None,
        );

        let sample = history.latest().expect("a second sample was pushed");
        assert_eq!(sample.render_skipped_delta, 0);
        assert_eq!(sample.output_skipped_delta, 0);
    }

    #[test]
    fn history_evicts_the_oldest_sample_once_full() {
        let mut history = StatsHistory::with_capacity(2);
        for (timestamp, fps) in [(1_000, 10.0), (2_000, 20.0), (3_000, 30.0)] {
            history.push_at(
                timestamp,
                ObsStats {
                    active_fps: fps,
                    ..stats()
                },
                None,
                None,
            );
        }

        assert_eq!(history.len(), 2);
        assert_eq!(history.series(StatsMetric::Fps), vec![20.0, 30.0]);
    }

    #[test]
    fn series_reads_metrics_oldest_to_newest() {
        let mut history = StatsHistory::default();
        history.push_at(1_000, stats(), Some(6000.0), Some(health()));
        history.push_at(
            2_000,
            ObsStats {
                output_skipped_frames: 9,
                ..stats()
            },
            Some(6100.0),
            Some(health()),
        );

        assert_eq!(
            history.series(StatsMetric::OutputSkippedPerInterval),
            vec![0.0, 2.0]
        );
    }

    #[test]
    fn clearing_drops_every_sample() {
        let mut history = StatsHistory::default();
        history.push_at(1_000, stats(), None, None);
        history.clear();

        assert!(history.is_empty());
        assert!(history.latest().is_none());
    }
}

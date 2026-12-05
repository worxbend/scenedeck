//! Recent history of OBS statistics polls.
//!
//! [`StatsHistory`] keeps the recent samples so the Stats page can draw them as
//! time series without re-querying OBS. The samples themselves are
//! Diagnostics observations.

use std::collections::VecDeque;

use crate::domain::diagnostics::observation::{ObsStats, StreamHealth};

/// Number of samples kept for the Stats page charts. At the one-second poll
/// cadence this is two minutes of history.
pub const STATS_HISTORY_CAPACITY: usize = 120;

/// One point in the recent statistics history.
///
/// OBS reports frame counters cumulatively since the process (or output)
/// started, so the deltas are derived on insert: they are what a "frames
/// dropped right now" chart needs, and the cumulative totals cannot show.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StatsSample {
    /// Local receive time, comparable with session activity timestamps.
    pub timestamp_unix_ms: u64,
    /// Process counters at the time of this sample.
    pub stats: ObsStats,
    /// Rolling stream bitrate derived from consecutive byte counter reads.
    pub bitrate_kbps: Option<f64>,
    /// Stream output health, when the stream status read succeeded.
    pub stream: Option<StreamHealth>,
    /// Render-thread frames missed since the previous sample.
    pub render_skipped_delta: u32,
    /// Output-thread frames skipped since the previous sample.
    pub output_skipped_delta: u32,
}

/// A metric that can be plotted as a time series from [`StatsHistory`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatsMetric {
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
    pub fn value(self, sample: &StatsSample) -> f64 {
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
pub struct StatsHistory {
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
    pub fn with_capacity(capacity: usize) -> Self {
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
    pub fn push_at(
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
    pub fn latest(&self) -> Option<&StatsSample> {
        self.samples.back()
    }

    /// Oldest-to-newest values for `metric`, ready to plot.
    pub fn series(&self, metric: StatsMetric) -> Vec<f64> {
        self.samples
            .iter()
            .map(|sample| metric.value(sample))
            .collect()
    }

    /// Locate an event on the charts' sample-index axis. Never interpolate a
    /// gap longer than five polls or a wall clock that moved backwards.
    pub fn event_fraction(&self, timestamp_unix_ms: u64) -> Option<f64> {
        let count = self.samples.len();
        let first = self.samples.front()?.timestamp_unix_ms;
        let last = self.samples.back()?.timestamp_unix_ms;
        if timestamp_unix_ms < first || timestamp_unix_ms > last {
            return None;
        }
        if self
            .samples
            .iter()
            .zip(self.samples.iter().skip(1))
            .any(|(a, b)| b.timestamp_unix_ms < a.timestamp_unix_ms)
        {
            return None;
        }
        if count > 1 && first == last {
            return None;
        }
        if count == 1 {
            return (timestamp_unix_ms == first).then_some(1.0);
        }
        if let Some(index) = self
            .samples
            .iter()
            .position(|sample| sample.timestamp_unix_ms == timestamp_unix_ms)
        {
            return Some(index as f64 / (count - 1) as f64);
        }
        for (index, (a, b)) in self
            .samples
            .iter()
            .zip(self.samples.iter().skip(1))
            .enumerate()
        {
            if a.timestamp_unix_ms < timestamp_unix_ms && timestamp_unix_ms < b.timestamp_unix_ms {
                let interval = b.timestamp_unix_ms - a.timestamp_unix_ms;
                if interval > 5_000 {
                    return None;
                }
                let part = (timestamp_unix_ms - a.timestamp_unix_ms) as f64 / interval as f64;
                return Some((index as f64 + part) / (count - 1) as f64);
            }
        }
        None
    }

    /// Number of samples currently retained.
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.samples.len()
    }

    /// Whether no sample has been recorded yet.
    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    /// Drop every retained sample, e.g. when the OBS session ends.
    pub fn clear(&mut self) {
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
    fn event_markers_follow_sample_positions_and_reject_gaps() {
        let mut history = StatsHistory::default();
        assert_eq!(history.event_fraction(0), None);
        history.push_at(1_000, stats(), None, None);
        assert_eq!(history.event_fraction(1_000), Some(1.0));
        history.push_at(2_000, stats(), None, None);
        history.push_at(4_000, stats(), None, None);
        assert_eq!(history.event_fraction(1_000), Some(0.0));
        assert_eq!(history.event_fraction(2_000), Some(0.5));
        assert_eq!(history.event_fraction(3_000), Some(0.75));
        assert_eq!(history.event_fraction(4_000), Some(1.0));
        assert_eq!(history.event_fraction(999), None);
        assert_eq!(history.event_fraction(4_001), None);
        history.push_at(20_000, stats(), None, None);
        assert_eq!(history.event_fraction(10_000), None);
        history.push_at(500, stats(), None, None);
        assert_eq!(history.event_fraction(2_000), None);
    }

    #[test]
    fn zero_timestamp_is_valid_but_duplicate_only_times_are_ambiguous() {
        let mut history = StatsHistory::default();
        history.push_at(0, stats(), None, None);
        assert_eq!(history.event_fraction(0), Some(1.0));
        history.push_at(0, stats(), None, None);
        assert_eq!(history.event_fraction(0), None);
        history.push_at(1_000, stats(), None, None);
        assert_eq!(history.event_fraction(1_000), Some(1.0));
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

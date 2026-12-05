//! Where a moment sits on the Stats page charts.
//!
//! The charts plot one point per statistics poll, so their horizontal axis is
//! the sample index, not wall-clock time. An activity marker has to be placed
//! on that axis.

use std::collections::VecDeque;
use std::time::Duration;

use crate::domain::reporting::stats::{StatsHistory, StatsSample};

/// Longest gap between two samples, counted in polls, across which an event
/// is still placed. A longer gap means polls were missed, and a position
/// inside it would be a guess.
const MAX_INTERPOLATED_POLLS: u32 = 5;

/// Locate `timestamp_unix_ms` on the charts' sample-index axis as a
/// `0.0..=1.0` fraction of the plotted width.
///
/// `None` when the moment is outside the retained samples, inside a gap
/// longer than [`MAX_INTERPOLATED_POLLS`] polls of `poll_interval`, or when
/// the wall clock moved backwards between samples.
pub(crate) fn event_fraction(
    history: &StatsHistory,
    timestamp_unix_ms: u64,
    poll_interval: Duration,
) -> Option<f64> {
    let samples = history.samples();
    let first = samples.front()?.timestamp_unix_ms;
    let last = samples.back()?.timestamp_unix_ms;
    if !(first..=last).contains(&timestamp_unix_ms) || !is_chronological(samples) {
        return None;
    }
    let last_index = samples.len() - 1;
    if last_index == 0 {
        return Some(1.0);
    }
    if first == last {
        return None;
    }
    let index = samples.partition_point(|sample| sample.timestamp_unix_ms < timestamp_unix_ms);
    let next = samples.get(index)?;
    if next.timestamp_unix_ms == timestamp_unix_ms {
        return Some(index as f64 / last_index as f64);
    }
    let previous_index = index.checked_sub(1)?;
    let previous = samples.get(previous_index)?;
    let part = gap_fraction(previous, next, timestamp_unix_ms, poll_interval)?;
    Some((previous_index as f64 + part) / last_index as f64)
}

fn is_chronological(samples: &VecDeque<StatsSample>) -> bool {
    samples
        .iter()
        .zip(samples.iter().skip(1))
        .all(|(earlier, later)| earlier.timestamp_unix_ms <= later.timestamp_unix_ms)
}

/// How far `timestamp_unix_ms` sits between two neighbouring samples, unless
/// polls were missed between them.
fn gap_fraction(
    previous: &StatsSample,
    next: &StatsSample,
    timestamp_unix_ms: u64,
    poll_interval: Duration,
) -> Option<f64> {
    let interval = next.timestamp_unix_ms - previous.timestamp_unix_ms;
    if Duration::from_millis(interval) > poll_interval.saturating_mul(MAX_INTERPOLATED_POLLS) {
        return None;
    }
    Some((timestamp_unix_ms - previous.timestamp_unix_ms) as f64 / interval as f64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::test_support::health::stats;

    const POLL: Duration = Duration::from_secs(1);

    fn history_at(timestamps: &[u64]) -> StatsHistory {
        let mut history = StatsHistory::default();
        for &timestamp in timestamps {
            history.push_at(timestamp, stats(), None, None);
        }
        history
    }

    #[test]
    fn event_markers_follow_sample_positions_and_reject_gaps() {
        let mut history = StatsHistory::default();
        assert_eq!(event_fraction(&history, 0, POLL), None);
        history.push_at(1_000, stats(), None, None);
        assert_eq!(event_fraction(&history, 1_000, POLL), Some(1.0));
        history.push_at(2_000, stats(), None, None);
        history.push_at(4_000, stats(), None, None);
        assert_eq!(event_fraction(&history, 1_000, POLL), Some(0.0));
        assert_eq!(event_fraction(&history, 2_000, POLL), Some(0.5));
        assert_eq!(event_fraction(&history, 3_000, POLL), Some(0.75));
        assert_eq!(event_fraction(&history, 4_000, POLL), Some(1.0));
        assert_eq!(event_fraction(&history, 999, POLL), None);
        assert_eq!(event_fraction(&history, 4_001, POLL), None);
        history.push_at(20_000, stats(), None, None);
        assert_eq!(event_fraction(&history, 10_000, POLL), None);
        history.push_at(500, stats(), None, None);
        assert_eq!(event_fraction(&history, 2_000, POLL), None);
    }

    #[test]
    fn zero_timestamp_is_valid_but_duplicate_only_times_are_ambiguous() {
        let mut history = StatsHistory::default();
        history.push_at(0, stats(), None, None);
        assert_eq!(event_fraction(&history, 0, POLL), Some(1.0));
        history.push_at(0, stats(), None, None);
        assert_eq!(event_fraction(&history, 0, POLL), None);
        history.push_at(1_000, stats(), None, None);
        assert_eq!(event_fraction(&history, 1_000, POLL), Some(1.0));
    }

    #[test]
    fn the_longest_placed_gap_follows_the_poll_cadence() {
        let history = history_at(&[0, 5_000, 15_000]);

        assert_eq!(event_fraction(&history, 2_500, POLL), Some(0.25));
        assert_eq!(event_fraction(&history, 10_000, POLL), None);
        assert_eq!(
            event_fraction(&history, 10_000, Duration::from_secs(2)),
            Some(0.75)
        );
        assert_eq!(
            event_fraction(&history, 2_500, Duration::from_millis(999)),
            None
        );
    }

    #[test]
    fn a_repeated_timestamp_is_placed_at_its_first_sample() {
        let history = history_at(&[1_000, 2_000, 2_000, 3_000, 5_000]);

        assert_eq!(event_fraction(&history, 2_000, POLL), Some(0.25));
        assert_eq!(event_fraction(&history, 2_500, POLL), Some(0.625));
    }
}

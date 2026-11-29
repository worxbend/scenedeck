//! How old an observation may be before a decision stops trusting it.

use std::time::{Duration, Instant};

/// Whether an observation received `at` is at most `limit` old at `now`.
///
/// A receipt time later than `now` is never fresh.
pub(crate) fn fresh_within(at: Instant, now: Instant, limit: Duration) -> bool {
    now.checked_duration_since(at)
        .is_some_and(|age| age <= limit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_observation_is_fresh_up_to_its_limit_and_never_from_the_future() {
        let at = Instant::now();
        let limit = Duration::from_secs(2);
        assert!(fresh_within(at, at, limit));
        assert!(fresh_within(at, at + limit, limit));
        assert!(!fresh_within(
            at,
            at + limit + Duration::from_millis(1),
            limit
        ));
        assert!(!fresh_within(at + Duration::from_millis(1), at, limit));
    }
}

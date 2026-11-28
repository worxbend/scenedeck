//! Clock reads, made at GTK entry points and handed to state as `Now`.

use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Milliseconds since the Unix epoch.
///
/// A clock set before the epoch reads as 0 and a value past `u64::MAX`
/// saturates, so callers always get a timestamp to store.
pub(crate) fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(u128::from(u64::MAX)) as u64
}

/// One reading of both clocks, taken once where a GTK callback starts.
///
/// State transitions receive this value instead of reading a clock, so every
/// timestamp written by one event agrees and tests can pass fixed times.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Now {
    /// Monotonic time, for ages and ordering within this process.
    pub instant: Instant,
    /// Wall-clock time, for stored and displayed timestamps.
    pub unix_ms: u64,
}

impl Now {
    pub(crate) fn capture() -> Self {
        Self {
            instant: Instant::now(),
            unix_ms: unix_ms(),
        }
    }
}

#[cfg(test)]
impl Now {
    /// A fixed reading `unix_ms` after a test epoch shared by the process, so
    /// both clocks move together and repeated values compare equal.
    pub(crate) fn fixture(unix_ms: u64) -> Self {
        static EPOCH: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        let epoch = *EPOCH.get_or_init(Instant::now);
        Self {
            instant: epoch + std::time::Duration::from_millis(unix_ms),
            unix_ms,
        }
    }
}

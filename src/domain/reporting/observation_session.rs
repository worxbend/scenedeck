//! The live interval bookmarks and the open report share.

use crate::infra::clock::Now;
use std::num::NonZeroU64;
use std::time::Instant;

/// One observation interval.
///
/// `generation` is the bookmark archive's session number. It is absent while
/// that archive has not loaded; a report still stores that case as `0`.
/// `epoch` is the wall-clock start, in Unix milliseconds. `started_at` is the
/// monotonic start elapsed time is measured from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ObservationSession {
    generation: Option<NonZeroU64>,
    epoch: u64,
    started_at: Instant,
}

impl ObservationSession {
    /// An interval whose archive number is not known yet.
    pub(crate) fn open(now: Now) -> Self {
        Self {
            generation: None,
            epoch: now.unix_ms,
            started_at: now.instant,
        }
    }

    /// The same interval, numbered from the archive. `0` is not a number.
    pub(crate) fn numbered(mut self, number: u64) -> Option<Self> {
        self.generation = Some(NonZeroU64::new(number)?);
        Some(self)
    }

    pub(crate) fn generation(self) -> Option<NonZeroU64> {
        self.generation
    }

    /// The session number a report stores. An unnumbered session stores `0`.
    pub(crate) fn persisted_number(self) -> u64 {
        self.generation.map(NonZeroU64::get).unwrap_or(0)
    }

    pub(crate) fn epoch(self) -> u64 {
        self.epoch
    }

    pub(crate) fn started_at(self) -> Instant {
        self.started_at
    }

    /// The reading this interval was opened with.
    pub(crate) fn started(self) -> Now {
        Now {
            instant: self.started_at,
            unix_ms: self.epoch,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unnumbered_session_stores_zero_and_refuses_a_zero_number() {
        let now = Now::fixture(1_000);
        let session = ObservationSession::open(now);
        assert_eq!(session.generation(), None);
        assert_eq!(session.persisted_number(), 0);
        assert_eq!(session.epoch(), 1_000);
        assert!(session.numbered(0).is_none());
        let numbered = session.numbered(4).expect("4 is a session number");
        assert_eq!(numbered.generation().map(NonZeroU64::get), Some(4));
        assert_eq!(numbered.persisted_number(), 4);
        assert_eq!(numbered.started_at(), now.instant);
        assert_eq!(numbered.started(), now);
    }
}

//! Counters that fence late results, one overflow policy per kind.
//! docs/adr/0002-observation-fences-and-counters.md explains the two kinds.

/// An equality fence: a result is current only when it carries the token of
/// the generation that issued it.
///
/// Advancing wraps at `u64::MAX`. Equality only needs each token to differ
/// from the one before it, and a stale token would have to survive 2^64
/// advances to match again.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Generation(u64);

impl Generation {
    pub(crate) fn advance(&mut self) {
        self.0 = self.0.wrapping_add(1);
    }

    /// The token a request carries back for comparison.
    pub(crate) const fn get(self) -> u64 {
        self.0
    }

    /// Whether a token issued as a plain number still names this generation.
    pub(crate) const fn is_current(self, token: u64) -> bool {
        self.0 == token
    }
}

/// An ordering fence: a result applies only when it is not older than the
/// newest one already applied.
///
/// Advancing saturates at `u64::MAX`. An ordering fence must never move
/// backwards, and wrapping would make every stale value look newer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Revision(u64);

impl Revision {
    /// Admits a revision that a controller event carries.
    pub(crate) const fn new(value: u64) -> Self {
        Self(value)
    }

    pub(crate) fn advance(&mut self) {
        self.0 = self.0.saturating_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_generation_advances_by_one() {
        let mut generation = Generation::default();
        generation.advance();
        assert_eq!(generation.get(), 1);
    }

    #[test]
    fn only_the_latest_token_is_current() {
        let mut generation = Generation::default();
        let issued = generation.get();
        assert!(generation.is_current(issued));
        generation.advance();
        assert!(!generation.is_current(issued));
        assert!(generation.is_current(generation.get()));
    }

    #[test]
    fn a_generation_wraps_instead_of_panicking() {
        let mut generation = Generation(u64::MAX);
        generation.advance();
        assert_eq!(generation, Generation::default());
    }

    #[test]
    fn a_revision_advances_past_every_older_revision() {
        let mut revision = Revision::new(4);
        revision.advance();
        assert!(Revision::new(4) < revision);
        assert_eq!(revision, Revision::new(5));
    }

    #[test]
    fn a_revision_saturates_instead_of_moving_backwards() {
        let mut revision = Revision::new(u64::MAX);
        revision.advance();
        assert_eq!(revision, Revision::new(u64::MAX));
        assert!(Revision::new(u64::MAX - 1) < revision);
    }
}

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
    fn a_generation_wraps_instead_of_panicking() {
        let mut generation = Generation(u64::MAX);
        generation.advance();
        assert_eq!(generation, Generation::default());
    }
}

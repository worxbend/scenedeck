//! Counters at a chosen value, reached through their own `advance`.

use crate::domain::revision::Generation;

pub(crate) fn generation(value: u64) -> Generation {
    let mut generation = Generation::default();
    for _ in 0..value {
        generation.advance();
    }
    generation
}

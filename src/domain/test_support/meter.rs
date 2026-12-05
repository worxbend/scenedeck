//! Meter readings for tests.

use crate::domain::audio::gain::{Decibels, LinearGain};
use crate::domain::audio::meter::{ChannelLevel, InputLevels};
use crate::domain::kernel::identity::InputName;

/// A digitally silent channel.
pub(crate) const SILENT_CHANNEL: ChannelLevel = ChannelLevel {
    magnitude_db: Decibels::new(f64::NEG_INFINITY),
    peak_db: Decibels::new(f64::NEG_INFINITY),
    input_peak_db: Decibels::new(f64::NEG_INFINITY),
};

/// A reading from `[magnitude, peak, inputPeak]` linear gains per channel, so
/// a test states levels the way OBS reports them. It mirrors the OBS adapter's
/// conversion, which owns the rule and its tests: an empty reading or any
/// negative or non-finite gain is marked invalid.
pub(crate) fn input_levels_from_mul(input: InputName, levels: &[[f32; 3]]) -> InputLevels {
    let db = |mul: f32| LinearGain::new(f64::from(mul)).to_db();
    InputLevels {
        input,
        valid: !levels.is_empty()
            && levels
                .iter()
                .flatten()
                .all(|mul| mul.is_finite() && *mul >= 0.0),
        channels: levels
            .iter()
            .map(|&[magnitude, peak, input_peak]| ChannelLevel {
                magnitude_db: db(magnitude),
                peak_db: db(peak),
                input_peak_db: db(input_peak),
            })
            .collect(),
    }
}

//! Audio inputs for tests.

use crate::domain::audio::gain::{Decibels, LinearGain};
use crate::domain::audio::input::AudioInput;

/// An input as OBS reports it: its name, its mute, and its gain as
/// `inputVolumeMul` and `inputVolumeDb`, so a test states the two numbers
/// OBS sends.
pub(crate) fn observed_input(name: &str, muted: bool, mul: f64, db: f64) -> AudioInput {
    AudioInput::new(name.into(), muted, LinearGain::new(mul), Decibels::new(db))
}

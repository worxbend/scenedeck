//! Audio inputs, gain and dB, meters, mixer selection and audio presets.

pub(crate) mod gain;
pub(crate) mod input;
pub(crate) mod meter;
pub(crate) mod mixer;
pub(crate) mod preset;

// Paths from before the audio context. P4-T13 moves the remaining callers to
// audio::input and deletes this.
pub use input::{AudioInput, AudioSourceScope};

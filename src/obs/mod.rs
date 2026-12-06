//! OBS WebSocket adapter layer.
//!
//! Controller code should use `ObsClient` and `ObsEventStream` instead of
//! importing raw `obws` response or event types outside this boundary.

mod audio;
mod audio_presets;

pub(crate) use audio::SceneAudioFilter;
mod bounded;
mod commands;
mod connect;
mod error;
mod operator_inputs;
mod requests;
mod scene_activation;
mod sources;

pub(crate) mod client;
pub(crate) mod event;
mod mapper;
#[cfg(test)]
pub(crate) mod testing;

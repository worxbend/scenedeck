//! `AppState` tests, one module per state slice.

mod audio;
mod connection;
mod event_sequence;
pub(in crate::controller::state) mod fixtures;
mod health;
mod outputs;
mod record_path;
mod telemetry;
mod topology;
mod workspace;

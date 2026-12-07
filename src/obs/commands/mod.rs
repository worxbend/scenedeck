//! Control writes, one module per command family.
//!
//! `client/control.rs` matches the action. The family sends the OBS requests.

mod audio;
mod output;
mod program;
mod source;

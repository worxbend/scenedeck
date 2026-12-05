//! Control writes, one module per command family.
//!
//! `client/control.rs` matches the action. The family sends the OBS requests.

mod audio;
mod output;
mod program;
mod source;

use crate::domain::control::ControlAction;
use crate::infra::error::AppError;

use super::error::{control_request, from_gate};
use super::requests::GateError;

/// A gate failure named for the command that sent it.
fn gate_failure(action: ControlAction, error: GateError) -> AppError {
    from_gate(control_request(&action), error)
}

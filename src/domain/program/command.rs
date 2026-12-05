//! Program controls an operator sends to OBS: scene activation, Studio Mode
//! and transitions.

use crate::domain::kernel::identity::SceneName;
use crate::domain::program::studio::{TransitionDuration, TransitionName};

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ProgramCommand {
    /// A click retains the observed mode as a precondition, never a cached target.
    ActivateScene {
        scene: SceneName,
        studio_enabled: bool,
    },
    SetStudioMode(bool),
    SetProgram(SceneName),
    Take,
    SetTransition(TransitionName),
    SetTransitionDuration(TransitionDuration),
}

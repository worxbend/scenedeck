//! The operating workspace: source inventory reads, operator actions, action
//! shortcuts and audio watch rules.

pub(crate) mod action_shortcut;
pub(crate) mod audio_rule;
pub(crate) mod operator_action;
pub(crate) mod operator_input;
pub(crate) mod request;

// Paths from before the workspace context. P4-T13 moves the remaining callers
// to workspace::request and deletes this.
pub(crate) use request::{ThumbnailRequest, WorkspaceObservation, WorkspaceRequest};

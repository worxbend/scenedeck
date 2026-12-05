//! Which audio inputs the operator asked to watch for silence or clipping.

use crate::domain::kernel::identity::ActionTarget;

/// Explicit opt-in audio expectations, stored in the show curation of the show workspace.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct AudioRule {
    pub(crate) target: ActionTarget,
    #[serde(default)]
    pub(crate) enabled: bool,
    #[serde(default)]
    pub(crate) silence: bool,
    #[serde(default)]
    pub(crate) clipping: bool,
}

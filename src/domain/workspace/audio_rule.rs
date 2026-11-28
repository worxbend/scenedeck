//! Which audio inputs the operator asked to watch for silence or clipping.

use crate::domain::workspace::operator_action::ActionTarget;

/// Explicit opt-in audio expectations, stored in the connection/collection registry.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct AudioRule {
    pub target: ActionTarget,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub silence: bool,
    #[serde(default)]
    pub clipping: bool,
}

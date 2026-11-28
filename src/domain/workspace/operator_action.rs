//! Stable operator intentions, resolved against current observations at execution.

use crate::domain::kernel::identity::ObsRef;
use serde::{Deserialize, Serialize};

/// An OBS object identity with a name fallback for older servers.
pub(crate) type ActionTarget = ObsRef<String>;

/// Actions shared by the palette and configurable operator controls.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "kebab-case")]
pub(crate) enum OperatorAction {
    Scene {
        target: ActionTarget,
    },
    OpenSource {
        target: ActionTarget,
    },
    SetMuted {
        target: ActionTarget,
        muted: bool,
    },
    ToggleMuted {
        target: ActionTarget,
    },
    SaveReplay,
    RestartMedia {
        target: ActionTarget,
    },
    SetFilterEnabled {
        target: ActionTarget,
        filter: String,
        enabled: bool,
    },
    ToggleFilter {
        target: ActionTarget,
        filter: String,
    },
}

/// One explicitly enabled control in the workspace's ordered Live strip.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct OperatorPin {
    pub action: OperatorAction,
    #[serde(default)]
    pub enabled: bool,
}

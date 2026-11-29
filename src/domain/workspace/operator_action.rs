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

impl OperatorAction {
    /// The OBS object the action acts on; saving the replay acts on none.
    pub fn target(&self) -> Option<&ActionTarget> {
        match self {
            Self::Scene { target }
            | Self::OpenSource { target }
            | Self::SetMuted { target, .. }
            | Self::ToggleMuted { target }
            | Self::RestartMedia { target }
            | Self::SetFilterEnabled { target, .. }
            | Self::ToggleFilter { target, .. } => Some(target),
            Self::SaveReplay => None,
        }
    }
}

/// One explicitly enabled control in the workspace's ordered Live strip.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct OperatorPin {
    pub action: OperatorAction,
    #[serde(default)]
    pub enabled: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_action_but_save_replay_names_its_target() {
        let target = ActionTarget {
            name: "Mic".into(),
            uuid: None,
        };
        let filter = String::from("Gate");
        let targeted = [
            OperatorAction::Scene {
                target: target.clone(),
            },
            OperatorAction::OpenSource {
                target: target.clone(),
            },
            OperatorAction::SetMuted {
                target: target.clone(),
                muted: true,
            },
            OperatorAction::ToggleMuted {
                target: target.clone(),
            },
            OperatorAction::RestartMedia {
                target: target.clone(),
            },
            OperatorAction::SetFilterEnabled {
                target: target.clone(),
                filter: filter.clone(),
                enabled: false,
            },
            OperatorAction::ToggleFilter {
                target: target.clone(),
                filter,
            },
        ];

        for action in &targeted {
            assert_eq!(action.target(), Some(&target), "{action:?}");
        }
        assert_eq!(OperatorAction::SaveReplay.target(), None);
    }
}

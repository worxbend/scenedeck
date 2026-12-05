//! Stable operator intentions, resolved against current observations at execution.

use crate::domain::kernel::identity::ActionTarget;
use crate::domain::workspace::source::FilterName;
use serde::{Deserialize, Serialize};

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
        filter: FilterName,
        enabled: bool,
    },
    ToggleFilter {
        target: ActionTarget,
        filter: FilterName,
    },
}

impl OperatorAction {
    /// The OBS object the action acts on; saving the replay acts on none.
    pub(crate) fn target(&self) -> Option<&ActionTarget> {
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
    pub(crate) action: OperatorAction,
    #[serde(default)]
    pub(crate) enabled: bool,
}

/// The show workspace's Live pins, in stored order.
///
/// The list is the on-disk array. Order and which pins are enabled are
/// decided here. A saved pin still loads as it was written.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct QuickActionPins(Vec<OperatorPin>);

#[cfg(test)]
impl From<Vec<OperatorPin>> for QuickActionPins {
    fn from(pins: Vec<OperatorPin>) -> Self {
        Self(pins)
    }
}

impl std::ops::Deref for QuickActionPins {
    type Target = [OperatorPin];

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<'a> IntoIterator for &'a QuickActionPins {
    type Item = &'a OperatorPin;
    type IntoIter = std::slice::Iter<'a, OperatorPin>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl QuickActionPins {
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Appends `pin` at the end of the strip.
    pub(crate) fn push(&mut self, pin: OperatorPin) {
        self.0.push(pin);
    }

    /// Turns every pin off and leaves its action in place.
    ///
    /// An imported show keeps the actions as evidence. They must not activate
    /// in this workspace until someone reviews them.
    pub(crate) fn disable_all(&mut self) {
        for pin in &mut self.0 {
            pin.enabled = false;
        }
    }

    /// Moves the pin at `index` one place earlier.
    ///
    /// `Some` is the index it lands on. `None` leaves the list alone: there
    /// is no pin at `index`, or it is already first.
    pub(crate) fn move_up(&mut self, index: usize) -> Option<usize> {
        let destination = index.checked_sub(1)?;
        if index >= self.0.len() {
            return None;
        }
        self.0.swap(index, destination);
        Some(destination)
    }

    /// Moves the pin at `index` one place later.
    ///
    /// `Some` is the index it lands on. `None` leaves the list alone: there
    /// is no pin at `index`, or it is already last.
    pub(crate) fn move_down(&mut self, index: usize) -> Option<usize> {
        let destination = index.checked_add(1).filter(|next| *next < self.0.len())?;
        self.0.swap(index, destination);
        Some(destination)
    }

    /// Drops the pin at `index`.
    ///
    /// `Some` is where focus should follow: the pin that slid into this
    /// place, or the new last pin. Removing the only pin returns `Some(0)`,
    /// which names no row. `None` means `index` was already missing.
    pub(crate) fn remove(&mut self, index: usize) -> Option<usize> {
        if index >= self.0.len() {
            return None;
        }
        self.0.remove(index);
        Some(index.min(self.0.len().saturating_sub(1)))
    }

    /// Replaces the action at `index` and keeps that pin's enabled flag.
    ///
    /// `false` means `index` was missing, and the list is unchanged. The same
    /// action written again still counts as a change: saving the open editor
    /// rewrites the pin.
    pub(crate) fn replace(&mut self, index: usize, action: OperatorAction) -> bool {
        let Some(pin) = self.0.get_mut(index) else {
            return false;
        };
        pin.action = action;
        true
    }

    /// Sets whether the pin at `index` is enabled.
    ///
    /// `false` means nothing changed: `index` is missing, or the pin already
    /// has `enabled`.
    pub(crate) fn set_enabled(&mut self, index: usize, enabled: bool) -> bool {
        let Some(pin) = self.0.get_mut(index) else {
            return false;
        };
        if pin.enabled == enabled {
            return false;
        }
        pin.enabled = enabled;
        true
    }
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
        let filter = FilterName::from("Gate");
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

    fn scene_pin(name: &str, enabled: bool) -> OperatorPin {
        OperatorPin {
            action: OperatorAction::Scene {
                target: ActionTarget {
                    name: name.into(),
                    uuid: None,
                },
            },
            enabled,
        }
    }

    #[test]
    fn moves_reorder_pins_and_report_where_the_pin_lands() {
        let mut pins = QuickActionPins::from(vec![
            scene_pin("a", true),
            scene_pin("b", false),
            scene_pin("c", true),
        ]);
        assert_eq!(pins.move_up(0), None);
        assert_eq!(pins[0].action, scene_pin("a", true).action);
        assert_eq!(pins.move_down(2), None);
        assert_eq!(pins.move_down(3), None);
        assert_eq!(pins.move_down(0), Some(1));
        assert_eq!(
            pins,
            QuickActionPins::from(vec![
                scene_pin("b", false),
                scene_pin("a", true),
                scene_pin("c", true),
            ])
        );
        assert_eq!(pins.move_up(1), Some(0));
        assert_eq!(pins[0].action, scene_pin("a", true).action);
        assert!(!pins[1].enabled);
    }

    #[test]
    fn remove_keeps_the_other_pins_and_names_the_focus_index() {
        let mut pins = QuickActionPins::from(vec![
            scene_pin("a", true),
            scene_pin("b", false),
            scene_pin("c", true),
        ]);
        assert_eq!(pins.remove(1), Some(1));
        assert_eq!(
            pins,
            QuickActionPins::from(vec![scene_pin("a", true), scene_pin("c", true)])
        );
        assert_eq!(pins.remove(1), Some(0));
        assert_eq!(pins, QuickActionPins::from(vec![scene_pin("a", true)]));
        assert_eq!(pins.remove(0), Some(0));
        assert!(pins.is_empty());
        assert_eq!(pins.remove(0), None);
    }

    #[test]
    fn replace_and_push_keep_enablement_and_append_at_the_end() {
        let mut pins = QuickActionPins::from(vec![scene_pin("a", false)]);
        assert!(pins.replace(0, OperatorAction::SaveReplay));
        assert!(!pins[0].enabled);
        assert_eq!(pins[0].action, OperatorAction::SaveReplay);
        assert!(!pins.replace(1, OperatorAction::SaveReplay));
        pins.push(scene_pin("b", true));
        assert_eq!(pins.len(), 2);
        assert_eq!(pins[1], scene_pin("b", true));
    }

    #[test]
    fn set_enabled_and_disable_all_change_only_enablement() {
        let mut pins = QuickActionPins::from(vec![scene_pin("a", true), scene_pin("b", false)]);
        assert!(!pins.set_enabled(0, true));
        assert!(pins.set_enabled(1, true));
        assert!(pins[0].enabled && pins[1].enabled);
        assert!(pins.set_enabled(0, false));
        assert!(!pins[0].enabled);
        assert!(pins[1].enabled);
        assert!(!pins.set_enabled(2, false));
        pins.disable_all();
        assert!(pins.iter().all(|pin| !pin.enabled));
        assert_eq!(pins[0].action, scene_pin("a", true).action);
        assert_eq!(pins[1].action, scene_pin("b", false).action);
    }
}

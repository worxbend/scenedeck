//! Persisted application shortcuts and conflicts independent of GTK.

use crate::domain::kernel::keystroke::Modifiers;
use crate::domain::program::deck::DeckSlot;
use crate::domain::program::hotkey::{SceneHotkeyConfig, SceneHotkeyStyle};
use crate::domain::workspace::operator_action::OperatorAction;
use serde::{Deserialize, Serialize};

/// A normalized logical key and exact modifier set, independent of scene order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ActionShortcut {
    pub(crate) key: String,
    pub(crate) modifiers: Modifiers,
}

/// A single workspace's explicit operator binding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ActionBinding {
    pub(crate) shortcut: ActionShortcut,
    pub(crate) action: OperatorAction,
    /// Imports default to disabled until reviewed in the destination workspace.
    #[serde(default)]
    pub(crate) enabled: bool,
}

/// The show workspace's action bindings, in stored order.
///
/// The list is the on-disk DTO: every saved shortcut loads, including one
/// [`ActionShortcut::new`] would refuse. [`Self::set`] and [`Self::set_enabled`]
/// are what refuse a new or newly enabled stroke. [`Self::matching`] leaves
/// a stored conflict inactive without rewriting the file.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct ActionBindings(Vec<ActionBinding>);

#[cfg(test)]
impl From<Vec<ActionBinding>> for ActionBindings {
    fn from(bindings: Vec<ActionBinding>) -> Self {
        Self(bindings)
    }
}

/// A key and exact modifier set the application binds for itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AppShortcut {
    pub(crate) key: &'static str,
    pub(crate) modifiers: Modifiers,
}

impl AppShortcut {
    pub(crate) const QUIT: Self = Self::ctrl("q");
    pub(crate) const RECONNECT: Self = Self::ctrl("r");
    pub(crate) const SETTINGS: Self = Self::ctrl(",");
    /// F1 is the desktop-wide convention for help.
    pub(crate) const HELP: Self = Self {
        key: "F1",
        modifiers: Modifiers::NONE,
    };
    pub(crate) const COMMAND_PALETTE: Self = Self::ctrl("k");

    const fn ctrl(key: &'static str) -> Self {
        Self {
            key,
            modifiers: Modifiers::CTRL,
        }
    }
}

/// Every application shortcut; no workspace binding may take one of these.
pub(crate) const RESERVED_APP_SHORTCUTS: [AppShortcut; 5] = [
    AppShortcut::QUIT,
    AppShortcut::RECONNECT,
    AppShortcut::SETTINGS,
    AppShortcut::HELP,
    AppShortcut::COMMAND_PALETTE,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShortcutConflict {
    Invalid,
    Application,
    SceneSlots,
    Duplicate,
}

impl ActionShortcut {
    /// A stroke the operator just pressed.
    ///
    /// A modifier key on its own, any other stroke [`Self::valid`] rejects,
    /// and an application shortcut are refused. A scene-slot clash depends
    /// on the slot settings, so [`ActionBindings`] decides that.
    pub(crate) fn new(
        key: impl Into<String>,
        modifiers: Modifiers,
    ) -> Result<Self, ShortcutConflict> {
        let shortcut = Self {
            key: key.into(),
            modifiers,
        };
        if modifier_only(&shortcut.key) || !shortcut.valid() {
            return Err(ShortcutConflict::Invalid);
        }
        if shortcut.is_reserved() {
            return Err(ShortcutConflict::Application);
        }
        Ok(shortcut)
    }

    pub(crate) fn valid(&self) -> bool {
        if function_key(&self.key) {
            return true;
        }
        let modified = self.modifiers.ctrl || self.modifiers.alt || self.modifiers.logo;
        modified && (self.key == "space" || one_lowercase_char(&self.key))
    }

    /// Detect conflicts even after the positional shortcut settings change.
    pub(crate) fn conflict<'a>(
        &self,
        slots: &SceneHotkeyConfig,
        others: impl Iterator<Item = &'a Self>,
    ) -> Option<ShortcutConflict> {
        if !self.valid() {
            return Some(ShortcutConflict::Invalid);
        }
        if self.is_reserved() {
            return Some(ShortcutConflict::Application);
        }
        let scene_slot_digit = (self.key.len() == 1)
            .then_some(self.key.as_bytes()[0])
            .filter(|byte| byte.is_ascii_digit())
            .map(|byte| byte - b'0');
        if slots.enabled
            && slots.style != SceneHotkeyStyle::Leader
            && slots.style.modifiers() == Some(self.modifiers)
            && scene_slot_digit.is_some_and(|digit| DeckSlot::for_digit(digit).is_some())
        {
            return Some(ShortcutConflict::SceneSlots);
        }
        if others.into_iter().any(|other| other == self) {
            return Some(ShortcutConflict::Duplicate);
        }
        None
    }

    fn is_reserved(&self) -> bool {
        RESERVED_APP_SHORTCUTS
            .iter()
            .any(|reserved| reserved.key == self.key && reserved.modifiers == self.modifiers)
    }
}

/// `F1`–`F24` in canonical decimal. `F01`, `F+1` and `F001` are not that form.
fn function_key(key: &str) -> bool {
    let Some(digits) = key.strip_prefix('F') else {
        return false;
    };
    let Ok(number) = digits.parse::<u8>() else {
        return false;
    };
    match number {
        1..=9 => digits.len() == 1,
        10..=24 => digits.len() == 2,
        _ => false,
    }
}

/// One character that is already its own lowercase expansion.
fn one_lowercase_char(key: &str) -> bool {
    let mut chars = key.chars();
    let Some(c) = chars.next() else {
        return false;
    };
    if chars.next().is_some() || c.is_control() || c.is_whitespace() {
        return false;
    }
    let mut lower = c.to_lowercase();
    lower.next() == Some(c) && lower.next().is_none()
}

impl ActionBindings {
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Turns every binding off and leaves its stroke in place.
    ///
    /// An imported show keeps the strokes as evidence. They must not activate
    /// in this workspace until someone reviews them.
    pub(crate) fn disable_all(&mut self) {
        for binding in &mut self.0 {
            binding.enabled = false;
        }
    }

    /// Appends a binding from a file or a fixture without checking it.
    #[cfg(test)]
    pub(crate) fn insert_stored(&mut self, binding: ActionBinding) {
        self.0.push(binding);
    }

    #[cfg(test)]
    pub(crate) fn clear(&mut self) {
        self.0.clear();
    }

    #[cfg(test)]
    pub(crate) fn as_slice(&self) -> &[ActionBinding] {
        &self.0
    }

    /// Why `shortcut` cannot be saved over `original`.
    ///
    /// The first stored binding equal to `original` is the row being edited,
    /// so it is not a duplicate of itself. Two identical rows still are:
    /// equality cannot tell them apart, and the second one counts.
    pub(crate) fn conflict_excluding(
        &self,
        shortcut: &ActionShortcut,
        original: Option<&ActionBinding>,
        slots: &SceneHotkeyConfig,
    ) -> Option<ShortcutConflict> {
        let mut skipped = false;
        shortcut.conflict(
            slots,
            self.0
                .iter()
                .filter(|binding| {
                    if !skipped && Some(*binding) == original {
                        skipped = true;
                        return false;
                    }
                    binding.enabled
                })
                .map(|binding| &binding.shortcut),
        )
    }

    /// The one enabled binding `shortcut` may activate.
    ///
    /// A second enabled row with the same stroke, or any conflict, activates
    /// nothing. The application and scene-slot keys keep the stroke.
    pub(crate) fn matching(
        &self,
        shortcut: &ActionShortcut,
        slots: &SceneHotkeyConfig,
    ) -> Option<&ActionBinding> {
        let mut matches = self
            .0
            .iter()
            .filter(|binding| binding.enabled && binding.shortcut == *shortcut);
        let binding = matches.next()?;
        if matches.next().is_some()
            || self
                .conflict_excluding(shortcut, Some(binding), slots)
                .is_some()
        {
            return None;
        }
        Some(binding)
    }

    /// Inserts `binding`, or replaces the row equal to `original`.
    ///
    /// `Ok(false)` means the edited row is gone, so nothing is written.
    /// A conflict leaves the list untouched.
    pub(crate) fn set(
        &mut self,
        binding: ActionBinding,
        original: Option<&ActionBinding>,
        slots: &SceneHotkeyConfig,
    ) -> Result<bool, ShortcutConflict> {
        if let Some(conflict) = self.conflict_excluding(&binding.shortcut, original, slots) {
            return Err(conflict);
        }
        let Some(original) = original else {
            self.0.push(binding);
            return Ok(true);
        };
        let Some(index) = self.position(original) else {
            return Ok(false);
        };
        self.0[index] = binding;
        Ok(true)
    }

    /// Drops the first row equal to `expected`.
    pub(crate) fn remove(&mut self, expected: &ActionBinding) -> bool {
        let Some(index) = self.position(expected) else {
            return false;
        };
        self.0.remove(index);
        true
    }

    /// Turns the row equal to `expected` on or off.
    ///
    /// Switching a conflicting row on is refused. Switching it off is not:
    /// that is how the operator clears a stroke the list will not activate.
    pub(crate) fn set_enabled(
        &mut self,
        expected: &ActionBinding,
        enabled: bool,
        slots: &SceneHotkeyConfig,
    ) -> Result<bool, ShortcutConflict> {
        let Some(index) = self.position(expected) else {
            return Ok(false);
        };
        if self.0[index].enabled == enabled {
            return Ok(false);
        }
        if enabled {
            if let Some(conflict) =
                self.conflict_excluding(&expected.shortcut, Some(expected), slots)
            {
                return Err(conflict);
            }
        }
        self.0[index].enabled = enabled;
        Ok(true)
    }

    fn position(&self, expected: &ActionBinding) -> Option<usize> {
        self.0.iter().position(|existing| existing == expected)
    }
}

impl std::ops::Deref for ActionBindings {
    type Target = [ActionBinding];

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<'a> IntoIterator for &'a ActionBindings {
    type Item = &'a ActionBinding;
    type IntoIter = std::slice::Iter<'a, ActionBinding>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

/// A modifier key pressed alone. It never becomes a shortcut.
fn modifier_only(key: &str) -> bool {
    key.is_empty()
        || matches!(
            key,
            "Control_L"
                | "Control_R"
                | "Alt_L"
                | "Alt_R"
                | "Shift_L"
                | "Shift_R"
                | "Super_L"
                | "Super_R"
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use ShortcutConflict::*;
    fn chord(key: &str) -> ActionShortcut {
        ActionShortcut {
            key: key.into(),
            modifiers: Modifiers::CTRL,
        }
    }
    fn replay(shortcut: ActionShortcut, enabled: bool) -> ActionBinding {
        ActionBinding {
            shortcut,
            action: OperatorAction::SaveReplay,
            enabled,
        }
    }
    #[test]
    fn conflicts_cover_reserved_shortcuts_duplicates_and_changed_slot_styles() {
        let slots = SceneHotkeyConfig::default();
        for key in ["q", "r", "k", ","] {
            assert_eq!(
                chord(key).conflict(&slots, std::iter::empty()),
                Some(Application)
            );
        }
        let help = ActionShortcut {
            key: "F1".into(),
            modifiers: Modifiers::NONE,
        };
        assert_eq!(help.conflict(&slots, std::iter::empty()), Some(Application));
        assert_eq!(chord("F1").conflict(&slots, std::iter::empty()), None);
        assert_eq!(
            chord("1").conflict(&slots, std::iter::empty()),
            Some(SceneSlots)
        );
        for digit in 0..=9 {
            let key = digit.to_string();
            assert_eq!(
                chord(&key).conflict(&slots, std::iter::empty()) == Some(SceneSlots),
                DeckSlot::for_digit(digit).is_some(),
                "{key}"
            );
        }
        assert_eq!(
            chord("m").conflict(&slots, std::iter::once(&chord("m"))),
            Some(Duplicate)
        );
        let alt = ActionShortcut {
            key: "1".into(),
            modifiers: Modifiers::ALT,
        };
        assert_eq!(alt.conflict(&slots, std::iter::empty()), None);
        let alt_slots = SceneHotkeyConfig {
            style: SceneHotkeyStyle::Alt,
            ..slots
        };
        assert_eq!(
            alt.conflict(&alt_slots, std::iter::empty()),
            Some(SceneSlots)
        );
        for key in ["Escape", "Tab", "Return", "F0", "F25", "F02", "A", ""] {
            assert_eq!(
                chord(key).conflict(&slots, std::iter::empty()),
                Some(Invalid)
            );
        }
        let mut bare = chord("m");
        bare.modifiers = Modifiers::NONE;
        assert!(!bare.valid());
        bare.key = "F8".into();
        assert!(bare.valid());
    }
    fn f_key(key: &str) -> ActionShortcut {
        ActionShortcut::new(key, Modifiers::NONE).unwrap()
    }

    #[test]
    fn new_refuses_modifier_only_and_reserved_strokes() {
        for (key, modifiers) in [
            ("", Modifiers::NONE),
            ("Control_L", Modifiers::CTRL),
            ("Shift_R", Modifiers::SHIFT),
            ("Super_L", Modifiers::SUPER),
            ("m", Modifiers::SHIFT),
            ("Escape", Modifiers::CTRL),
        ] {
            assert_eq!(ActionShortcut::new(key, modifiers), Err(Invalid), "{key}");
        }
        assert_eq!(ActionShortcut::new("q", Modifiers::CTRL), Err(Application));
        assert_eq!(ActionShortcut::new("F1", Modifiers::NONE), Err(Application));
        assert_eq!(f_key("F8").key, "F8");
        assert!(ActionShortcut::new("1", Modifiers::CTRL).is_ok());
        assert!(ActionShortcut::new("F1", Modifiers::CTRL).is_ok());
    }
    #[test]
    fn bindings_keep_one_enabled_stroke_and_skip_the_row_being_edited() {
        let slots = SceneHotkeyConfig::default();
        let kept = replay(f_key("F8"), true);
        let mut bindings = ActionBindings::from(vec![kept.clone()]);
        assert_eq!(bindings.matching(&kept.shortcut, &slots), Some(&kept));
        let edited = replay(f_key("F9"), true);
        assert_eq!(bindings.set(edited.clone(), Some(&kept), &slots), Ok(true));
        assert_eq!(bindings.as_slice(), std::slice::from_ref(&edited));
        assert_eq!(bindings.set(edited.clone(), None, &slots), Err(Duplicate));
        assert_eq!(bindings.len(), 1);
        let again = replay(ActionShortcut::new("m", Modifiers::CTRL).unwrap(), true);
        assert_eq!(bindings.set(again.clone(), Some(&edited), &slots), Ok(true));
        assert_eq!(
            bindings.conflict_excluding(&again.shortcut, Some(&again), &slots),
            None
        );
        bindings.insert_stored(again.clone());
        assert_eq!(
            bindings.conflict_excluding(&again.shortcut, Some(&again), &slots),
            Some(Duplicate)
        );
        assert!(bindings.matching(&again.shortcut, &slots).is_none());
        assert!(bindings.remove(&again));
        assert_eq!(bindings.matching(&again.shortcut, &slots), Some(&again));
        assert!(!bindings.remove(&kept));
        assert_eq!(bindings.set(kept.clone(), Some(&kept), &slots), Ok(false));
    }
    #[test]
    fn set_refuses_scene_slots_reserved_and_modifier_only_strokes() {
        let slots = SceneHotkeyConfig::default();
        let mut bindings = ActionBindings::default();
        assert_eq!(
            bindings.set(replay(chord("1"), true), None, &slots),
            Err(SceneSlots)
        );
        assert_eq!(
            bindings.set(replay(chord("q"), true), None, &slots),
            Err(Application)
        );
        let modifier = ActionShortcut {
            key: "Alt_L".into(),
            modifiers: Modifiers::ALT,
        };
        assert_eq!(
            bindings.set(replay(modifier, true), None, &slots),
            Err(Invalid)
        );
        assert!(bindings.is_empty());
        let leader = SceneHotkeyConfig {
            style: SceneHotkeyStyle::Leader,
            ..slots
        };
        assert_eq!(
            bindings.set(replay(chord("1"), true), None, &leader),
            Ok(true)
        );
    }

    #[test]
    fn set_enabled_refuses_a_second_stroke_and_still_turns_one_off() {
        let slots = SceneHotkeyConfig::default();
        let first = replay(f_key("F8"), true);
        let second = replay(first.shortcut.clone(), false);
        let mut bindings = ActionBindings::from(vec![first.clone(), second.clone()]);
        assert_eq!(bindings.set_enabled(&second, true, &slots), Err(Duplicate));
        assert!(!bindings[1].enabled);
        assert_eq!(bindings.set_enabled(&first, false, &slots), Ok(true));
        assert!(!bindings[0].enabled);
        assert_eq!(bindings.set_enabled(&second, true, &slots), Ok(true));
        let enabled = bindings[0].clone();
        assert!(enabled.enabled);
        assert!(bindings.matching(&enabled.shortcut, &slots).is_some());
        assert_eq!(bindings.set_enabled(&enabled, true, &slots), Ok(false));
    }

    #[test]
    fn a_stored_modifier_only_shortcut_loads_and_stays_inactive() {
        let stored = ActionBindings::from(vec![replay(
            ActionShortcut {
                key: "Control_L".into(),
                modifiers: Modifiers::CTRL,
            },
            true,
        )]);
        let loaded: ActionBindings =
            serde_json::from_str(&serde_json::to_string(&stored).unwrap()).unwrap();
        assert_eq!(loaded, stored);
        assert!(loaded[0].enabled);
        assert!(loaded
            .matching(&loaded[0].shortcut, &SceneHotkeyConfig::default())
            .is_none());
    }

    #[test]
    fn disable_all_keeps_strokes_and_turns_them_off() {
        let on = replay(f_key("F8"), true);
        let off = replay(f_key("F9"), false);
        let mut bindings = ActionBindings::from(vec![on.clone(), off]);
        bindings.disable_all();
        assert!(bindings.iter().all(|binding| !binding.enabled));
        assert_eq!(bindings[0].shortcut, on.shortcut);
        assert_eq!(bindings[0].action, on.action);
    }
}

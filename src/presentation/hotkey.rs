//! Labels for scene hotkeys (Program context): hotkey styles, leader keys,
//! the shortcut on each scene card and the hint above the Live scene grid.

use crate::fl;

use super::LocalizedLabel;
use crate::domain::program::deck::DeckSlot;
use crate::domain::program::hotkey::{LeaderKey, SceneHotkeyConfig, SceneHotkeyStyle};
use crate::infra::i18n::LANGUAGE_LOADER;

impl LocalizedLabel for SceneHotkeyStyle {
    fn label(&self) -> String {
        match self {
            Self::Plain => fl!(LANGUAGE_LOADER, "hotkey-style-plain"),
            Self::Ctrl => fl!(LANGUAGE_LOADER, "hotkey-style-ctrl"),
            Self::Alt => fl!(LANGUAGE_LOADER, "hotkey-style-alt"),
            Self::Shift => fl!(LANGUAGE_LOADER, "hotkey-style-shift"),
            Self::Super => fl!(LANGUAGE_LOADER, "hotkey-style-super"),
            Self::CtrlAlt => fl!(LANGUAGE_LOADER, "hotkey-style-ctrl-alt"),
            Self::CtrlShift => fl!(LANGUAGE_LOADER, "hotkey-style-ctrl-shift"),
            Self::Leader => fl!(LANGUAGE_LOADER, "hotkey-style-leader"),
        }
    }
}

impl LocalizedLabel for LeaderKey {
    fn label(&self) -> String {
        match self {
            Self::Space => fl!(LANGUAGE_LOADER, "hotkey-leader-space"),
            Self::Comma => fl!(LANGUAGE_LOADER, "hotkey-leader-comma"),
            Self::Semicolon => fl!(LANGUAGE_LOADER, "hotkey-leader-semicolon"),
            Self::Backslash => fl!(LANGUAGE_LOADER, "hotkey-leader-backslash"),
            Self::Grave => fl!(LANGUAGE_LOADER, "hotkey-leader-grave"),
        }
    }
}

/// Modifier prefix shown in shortcut labels, e.g. `Ctrl+`.
///
/// Built from [`SceneHotkeyStyle::modifiers`] in ctrl, alt, shift, logo order.
/// Plain and Leader contribute nothing. Each catalog word already ends in `+`,
/// and every shipped locale's combined prefix is that concatenation.
fn modifier_prefix(style: SceneHotkeyStyle) -> String {
    let Some(modifiers) = style.modifiers() else {
        return String::new();
    };
    [
        modifiers
            .ctrl
            .then(|| fl!(LANGUAGE_LOADER, "hotkey-modifier-ctrl")),
        modifiers
            .alt
            .then(|| fl!(LANGUAGE_LOADER, "hotkey-modifier-alt")),
        modifiers
            .shift
            .then(|| fl!(LANGUAGE_LOADER, "hotkey-modifier-shift")),
        modifiers
            .logo
            .then(|| fl!(LANGUAGE_LOADER, "hotkey-modifier-super")),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Label printed on a scene card's shortcut badge.
pub(crate) fn slot_badge(slot: DeckSlot) -> Option<String> {
    slot.digit().map(|digit| digit.to_string())
}

/// Full shortcut label for one slot, e.g. `Ctrl+1` or `Space then 1`.
///
/// Returns `None` when hotkeys are off or the slot is past
/// [`DeckSlot::LAST_WITH_DIGIT`].
pub(crate) fn shortcut_label(config: &SceneHotkeyConfig, slot: DeckSlot) -> Option<String> {
    if !config.enabled {
        return None;
    }
    let digit = slot.digit()?;
    Some(match config.style {
        SceneHotkeyStyle::Leader => fl!(
            LANGUAGE_LOADER,
            "hotkey-shortcut-leader",
            leader = config.leader.label(),
            digit = digit.to_string()
        ),
        style => format!("{}{digit}", modifier_prefix(style)),
    })
}

/// One-line summary shown above the Live scene cards, e.g. `Ctrl+1 … 0`.
///
/// Returns `None` when hotkeys are off, so the hint can be hidden.
pub(crate) fn hint_label(config: &SceneHotkeyConfig) -> Option<String> {
    if !config.enabled {
        return None;
    }
    Some(match config.style {
        SceneHotkeyStyle::Leader => fl!(
            LANGUAGE_LOADER,
            "hotkey-hint-leader",
            leader = config.leader.label()
        ),
        SceneHotkeyStyle::Plain => fl!(LANGUAGE_LOADER, "hotkey-hint-plain"),
        style => fl!(
            LANGUAGE_LOADER,
            "hotkey-hint-modifier",
            modifier = modifier_prefix(style)
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcut_labels_describe_the_configured_binding() {
        let ctrl = SceneHotkeyConfig::default();
        assert_eq!(
            shortcut_label(&ctrl, DeckSlot::FIRST).as_deref(),
            Some("Ctrl+1")
        );
        assert_eq!(
            shortcut_label(&ctrl, DeckSlot::LAST_WITH_DIGIT).as_deref(),
            Some("Ctrl+0")
        );
        assert_eq!(
            shortcut_label(&ctrl, DeckSlot::new(DeckSlot::DIGIT_KEYS)),
            None
        );

        let plain = SceneHotkeyConfig {
            style: SceneHotkeyStyle::Plain,
            ..SceneHotkeyConfig::default()
        };
        assert_eq!(
            shortcut_label(&plain, DeckSlot::new(2)).as_deref(),
            Some("3")
        );

        let leader = SceneHotkeyConfig {
            style: SceneHotkeyStyle::Leader,
            leader: LeaderKey::Space,
            ..SceneHotkeyConfig::default()
        };
        assert_eq!(
            shortcut_label(&leader, DeckSlot::FIRST).as_deref(),
            Some("Space then 1")
        );

        let ctrl_alt = SceneHotkeyConfig {
            style: SceneHotkeyStyle::CtrlAlt,
            ..SceneHotkeyConfig::default()
        };
        assert_eq!(
            shortcut_label(&ctrl_alt, DeckSlot::FIRST).as_deref(),
            Some("Ctrl+Alt+1")
        );
        let ctrl_shift = SceneHotkeyConfig {
            style: SceneHotkeyStyle::CtrlShift,
            ..SceneHotkeyConfig::default()
        };
        assert_eq!(
            shortcut_label(&ctrl_shift, DeckSlot::FIRST).as_deref(),
            Some("Ctrl+Shift+1")
        );
        assert_eq!(
            modifier_prefix(SceneHotkeyStyle::CtrlAlt),
            fl!(LANGUAGE_LOADER, "hotkey-modifier-ctrl-alt")
        );
        assert_eq!(
            modifier_prefix(SceneHotkeyStyle::CtrlShift),
            fl!(LANGUAGE_LOADER, "hotkey-modifier-ctrl-shift")
        );
    }

    #[test]
    fn disabled_hotkeys_have_no_labels_or_hint() {
        let config = SceneHotkeyConfig {
            enabled: false,
            ..SceneHotkeyConfig::default()
        };

        assert_eq!(shortcut_label(&config, DeckSlot::FIRST), None);
        assert_eq!(hint_label(&config), None);
    }

    #[test]
    fn hint_label_matches_the_configured_style() {
        let hint = |style, leader| {
            hint_label(&SceneHotkeyConfig {
                style,
                leader,
                ..SceneHotkeyConfig::default()
            })
            .unwrap()
        };

        assert_eq!(
            hint(SceneHotkeyStyle::Plain, LeaderKey::Space),
            "Press 1 … 0"
        );
        assert_eq!(
            hint(SceneHotkeyStyle::Alt, LeaderKey::Space),
            "Press Alt+1 … 0"
        );
        assert_eq!(
            hint(SceneHotkeyStyle::CtrlAlt, LeaderKey::Space),
            "Press Ctrl+Alt+1 … 0"
        );
        assert_eq!(
            hint(SceneHotkeyStyle::CtrlShift, LeaderKey::Space),
            "Press Ctrl+Shift+1 … 0"
        );
        assert_eq!(
            hint(SceneHotkeyStyle::Leader, LeaderKey::Comma),
            "Press Comma, then 1 … 0"
        );
    }
}

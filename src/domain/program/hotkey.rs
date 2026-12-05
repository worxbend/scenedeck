//! Scene-switch keyboard shortcuts for the Live page.
//!
//! Slots follow the workspace's saved Inventory order, before search, deck
//! filters or favorite presentation. This module turns that stable slot index
//! into a keyboard binding: a digit key, optionally qualified by modifiers or
//! preceded by a vim-style leader key.
//!
//! Everything here is GTK-free. [`resolver`] owns the leader state machine,
//! and `ui::hotkeys` translates GDK key events into
//! [`KeyStroke`](crate::domain::kernel::keystroke::KeyStroke).

use crate::domain::kernel::keystroke::{KeySymbol, Modifiers};
use crate::domain::kernel::string_enum::string_enum_serde;
use serde::{Deserialize, Serialize};

pub(crate) mod resolver;

/// Number of scene cards reachable by a digit key: `1`–`9` then `0`.
pub(crate) const MAX_SLOTS: usize = 10;

/// Slot index for a digit key, or `None` when the digit has no slot.
///
/// `1`–`9` map to the first nine cards and `0` maps to the tenth, matching the
/// row of digits on a keyboard rather than their numeric value.
pub(crate) const fn slot_for_digit(digit: u8) -> Option<usize> {
    match digit {
        1..=9 => Some(digit as usize - 1),
        0 => Some(9),
        _ => None,
    }
}

/// Digit key that activates `slot`, or `None` for slots past [`MAX_SLOTS`].
pub(crate) const fn digit_for_slot(slot: usize) -> Option<u8> {
    match slot {
        0..=8 => Some(slot as u8 + 1),
        9 => Some(0),
        _ => None,
    }
}

/// Label printed on a scene card's shortcut badge.
pub(crate) fn slot_badge(slot: usize) -> Option<String> {
    digit_for_slot(slot).map(|digit| digit.to_string())
}

// ── Binding style ─────────────────────────────────────────────────────────────

/// How a scene slot is reached from the keyboard.
#[derive(Debug, Default, Clone, Copy, Eq, PartialEq)]
pub(crate) enum SceneHotkeyStyle {
    /// Bare digit keys, with no modifier held.
    Plain,
    /// `Ctrl` + digit. The default: it cannot fire while typing.
    #[default]
    Ctrl,
    /// `Alt` + digit.
    Alt,
    /// `Shift` + digit.
    Shift,
    /// `Super` + digit.
    Super,
    /// `Ctrl+Alt` + digit.
    CtrlAlt,
    /// `Ctrl+Shift` + digit.
    CtrlShift,
    /// A leader key pressed and released, then a digit (vim style).
    Leader,
}

impl SceneHotkeyStyle {
    /// Stable display order used by the Settings picker.
    pub(crate) const ALL: [Self; 8] = [
        Self::Plain,
        Self::Ctrl,
        Self::Alt,
        Self::Shift,
        Self::Super,
        Self::CtrlAlt,
        Self::CtrlShift,
        Self::Leader,
    ];

    /// Persisted config value.
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Plain => "plain",
            Self::Ctrl => "ctrl",
            Self::Alt => "alt",
            Self::Shift => "shift",
            Self::Super => "super",
            Self::CtrlAlt => "ctrl-alt",
            Self::CtrlShift => "ctrl-shift",
            Self::Leader => "leader",
        }
    }

    /// Modifiers that must be held with the digit, or `None` for [`Self::Leader`],
    /// which is driven by [`resolver`] instead.
    pub(crate) const fn modifiers(self) -> Option<Modifiers> {
        match self {
            Self::Plain => Some(Modifiers::NONE),
            Self::Ctrl => Some(Modifiers::CTRL),
            Self::Alt => Some(Modifiers::ALT),
            Self::Shift => Some(Modifiers::SHIFT),
            Self::Super => Some(Modifiers::SUPER),
            Self::CtrlAlt => Some(Modifiers::CTRL.with(Modifiers::ALT)),
            Self::CtrlShift => Some(Modifiers::CTRL.with(Modifiers::SHIFT)),
            Self::Leader => None,
        }
    }
}

impl std::str::FromStr for SceneHotkeyStyle {
    /// Parsing never fails: unknown persisted values fall back to `Ctrl`.
    type Err = std::convert::Infallible;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s {
            "plain" | "none" => Self::Plain,
            "alt" => Self::Alt,
            "shift" => Self::Shift,
            "super" | "logo" => Self::Super,
            "ctrl-alt" => Self::CtrlAlt,
            "ctrl-shift" => Self::CtrlShift,
            "leader" => Self::Leader,
            _ => Self::Ctrl,
        })
    }
}

string_enum_serde!(SceneHotkeyStyle);

// ── Leader key ────────────────────────────────────────────────────────────────

/// Key that starts a vim-style two-stroke scene shortcut.
#[derive(Debug, Default, Clone, Copy, Eq, PartialEq)]
pub(crate) enum LeaderKey {
    /// Space bar — the vim convention.
    #[default]
    Space,
    /// `,`
    Comma,
    /// `;`
    Semicolon,
    /// `\`
    Backslash,
    /// `` ` ``
    Grave,
}

impl LeaderKey {
    /// Stable display order used by the Settings picker.
    pub(crate) const ALL: [Self; 5] = [
        Self::Space,
        Self::Comma,
        Self::Semicolon,
        Self::Backslash,
        Self::Grave,
    ];

    /// Persisted config value.
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Space => "space",
            Self::Comma => "comma",
            Self::Semicolon => "semicolon",
            Self::Backslash => "backslash",
            Self::Grave => "grave",
        }
    }

    /// Key symbol this leader is pressed as.
    pub(crate) const fn symbol(self) -> KeySymbol {
        match self {
            Self::Space => KeySymbol::Space,
            Self::Comma => KeySymbol::Comma,
            Self::Semicolon => KeySymbol::Semicolon,
            Self::Backslash => KeySymbol::Backslash,
            Self::Grave => KeySymbol::Grave,
        }
    }
}

impl std::str::FromStr for LeaderKey {
    /// Parsing never fails: unknown persisted values fall back to `Space`.
    type Err = std::convert::Infallible;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s {
            "comma" => Self::Comma,
            "semicolon" => Self::Semicolon,
            "backslash" => Self::Backslash,
            "grave" | "backtick" => Self::Grave,
            _ => Self::Space,
        })
    }
}

string_enum_serde!(LeaderKey);

// ── Configuration ─────────────────────────────────────────────────────────────

/// Smallest leader window a user can configure, in milliseconds.
pub(crate) const MIN_LEADER_TIMEOUT_MS: u64 = 250;
/// Largest leader window a user can configure, in milliseconds.
pub(crate) const MAX_LEADER_TIMEOUT_MS: u64 = 5_000;
/// Leader window applied when none is configured.
pub(crate) const DEFAULT_LEADER_TIMEOUT_MS: u64 = 1_500;

/// User preferences for Live-page scene shortcuts.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
pub(crate) struct SceneHotkeyConfig {
    /// Whether digit shortcuts switch scenes at all.
    #[serde(default = "default_enabled")]
    pub(crate) enabled: bool,
    /// Which key combination activates a scene slot.
    #[serde(default)]
    pub(crate) style: SceneHotkeyStyle,
    /// Leader key used when `style` is [`SceneHotkeyStyle::Leader`].
    #[serde(default)]
    pub(crate) leader: LeaderKey,
    /// How long an armed leader waits for its digit, in milliseconds.
    #[serde(default = "default_leader_timeout_ms")]
    pub(crate) leader_timeout_ms: u64,
}

const fn default_enabled() -> bool {
    true
}

const fn default_leader_timeout_ms() -> u64 {
    DEFAULT_LEADER_TIMEOUT_MS
}

impl Default for SceneHotkeyConfig {
    fn default() -> Self {
        Self {
            enabled: default_enabled(),
            style: SceneHotkeyStyle::default(),
            leader: LeaderKey::default(),
            leader_timeout_ms: default_leader_timeout_ms(),
        }
    }
}

impl SceneHotkeyConfig {
    /// Leader window, clamped to the range the Settings page offers.
    ///
    /// Hand-edited config files can hold anything; clamping here keeps a `0`
    /// from making the leader impossible to use.
    pub(crate) const fn leader_timeout(self) -> std::time::Duration {
        let millis = if self.leader_timeout_ms < MIN_LEADER_TIMEOUT_MS {
            MIN_LEADER_TIMEOUT_MS
        } else if self.leader_timeout_ms > MAX_LEADER_TIMEOUT_MS {
            MAX_LEADER_TIMEOUT_MS
        } else {
            self.leader_timeout_ms
        };
        std::time::Duration::from_millis(millis)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits_map_to_slots_with_zero_last() {
        assert_eq!(slot_for_digit(1), Some(0));
        assert_eq!(slot_for_digit(9), Some(8));
        assert_eq!(slot_for_digit(0), Some(9));
        assert_eq!(slot_for_digit(10), None);
    }

    #[test]
    fn slots_round_trip_through_digits() {
        for slot in 0..MAX_SLOTS {
            let digit = digit_for_slot(slot).unwrap();
            assert_eq!(slot_for_digit(digit), Some(slot));
        }
        assert_eq!(digit_for_slot(MAX_SLOTS), None);
    }

    #[test]
    fn styles_require_an_exact_modifier_set() {
        assert_eq!(
            SceneHotkeyStyle::Ctrl.modifiers(),
            Some(Modifiers {
                ctrl: true,
                ..Modifiers::NONE
            })
        );
        assert_eq!(
            SceneHotkeyStyle::CtrlAlt.modifiers(),
            Some(Modifiers {
                ctrl: true,
                alt: true,
                ..Modifiers::NONE
            })
        );
        assert_eq!(SceneHotkeyStyle::Plain.modifiers(), Some(Modifiers::NONE));
        assert_eq!(SceneHotkeyStyle::Leader.modifiers(), None);
    }

    #[test]
    fn style_keys_round_trip_and_unknown_values_fall_back_to_ctrl() {
        for style in SceneHotkeyStyle::ALL {
            assert_eq!(style.as_str().parse(), Ok(style));
        }
        assert_eq!(
            "chord".parse::<SceneHotkeyStyle>(),
            Ok(SceneHotkeyStyle::Ctrl)
        );
    }

    #[test]
    fn leader_keys_round_trip_and_unknown_values_fall_back_to_space() {
        for leader in LeaderKey::ALL {
            assert_eq!(leader.as_str().parse(), Ok(leader));
        }
        assert_eq!("meta".parse::<LeaderKey>(), Ok(LeaderKey::Space));
    }

    #[test]
    fn config_serializes_enums_as_lowercase_strings() {
        let config = SceneHotkeyConfig {
            style: SceneHotkeyStyle::CtrlShift,
            leader: LeaderKey::Semicolon,
            ..SceneHotkeyConfig::default()
        };

        let json = serde_json::to_string(&config).unwrap();

        assert!(json.contains(r#""style":"ctrl-shift""#));
        assert!(json.contains(r#""leader":"semicolon""#));
        assert_eq!(
            serde_json::from_str::<SceneHotkeyConfig>(&json).unwrap(),
            config
        );
    }

    #[test]
    fn leader_timeout_clamps_hand_edited_values() {
        let timeout = |millis| {
            SceneHotkeyConfig {
                leader_timeout_ms: millis,
                ..SceneHotkeyConfig::default()
            }
            .leader_timeout()
            .as_millis() as u64
        };

        assert_eq!(timeout(0), MIN_LEADER_TIMEOUT_MS);
        assert_eq!(timeout(900), 900);
        assert_eq!(timeout(60_000), MAX_LEADER_TIMEOUT_MS);
    }
}

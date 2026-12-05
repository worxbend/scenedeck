//! Key strokes: the keys and modifier sets every keyboard binding is matched
//! against.
//!
//! Scene hotkeys, operator action bindings and application shortcuts all speak
//! this vocabulary. It is GTK-free: `ui` translates GDK key events into
//! [`KeyStroke`] and GDK modifier masks into [`Modifiers`].

use serde::{Deserialize, Serialize};

/// Modifier keys held down when a key was pressed.
///
/// Compared for equality, never as a subset: `Ctrl+Alt+1` must not trigger a
/// binding configured as `Ctrl` + digit.
#[derive(Debug, Default, Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Modifiers {
    /// Control key.
    pub(crate) ctrl: bool,
    /// Alt / Meta key.
    pub(crate) alt: bool,
    /// Shift key.
    pub(crate) shift: bool,
    /// Super / Windows key.
    pub(crate) logo: bool,
}

impl Modifiers {
    /// No modifiers held.
    pub(crate) const NONE: Self = Self {
        ctrl: false,
        alt: false,
        shift: false,
        logo: false,
    };

    /// Control alone.
    pub(crate) const CTRL: Self = Self {
        ctrl: true,
        ..Self::NONE
    };
    /// Alt alone.
    pub(crate) const ALT: Self = Self {
        alt: true,
        ..Self::NONE
    };
    /// Shift alone.
    pub(crate) const SHIFT: Self = Self {
        shift: true,
        ..Self::NONE
    };
    /// Super alone.
    pub(crate) const SUPER: Self = Self {
        logo: true,
        ..Self::NONE
    };

    /// This set with every modifier of `other` held as well.
    pub(crate) const fn with(self, other: Self) -> Self {
        Self {
            ctrl: self.ctrl || other.ctrl,
            alt: self.alt || other.alt,
            shift: self.shift || other.shift,
            logo: self.logo || other.logo,
        }
    }

    /// Whether no modifier is held.
    pub(crate) const fn is_empty(self) -> bool {
        !self.ctrl && !self.alt && !self.shift && !self.logo
    }
}

/// The subset of keyboard keys scene hotkeys care about.
///
/// `ui::hotkeys` maps GDK keyvals onto this; every other key is [`Self::Other`].
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub(crate) enum KeySymbol {
    /// A digit from the number row or the keypad.
    Digit(u8),
    /// Space bar.
    Space,
    /// `,`
    Comma,
    /// `;`
    Semicolon,
    /// `\`
    Backslash,
    /// `` ` ``
    Grave,
    /// Escape, which cancels an armed leader.
    Escape,
    /// A modifier key on its own. Never cancels an armed leader.
    Modifier,
    /// Any other key.
    Other,
}

/// One key press: a symbol plus the modifiers held with it.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub(crate) struct KeyStroke {
    /// Key that was pressed.
    pub(crate) key: KeySymbol,
    /// Modifiers held down at the time.
    pub(crate) modifiers: Modifiers,
}

impl KeyStroke {
    /// Build a key stroke.
    pub(crate) const fn new(key: KeySymbol, modifiers: Modifiers) -> Self {
        Self { key, modifiers }
    }

    /// Digit pressed with no modifiers held, if any.
    pub(crate) const fn bare_digit(self) -> Option<u8> {
        match self.key {
            KeySymbol::Digit(digit) if self.modifiers.is_empty() => Some(digit),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bare_digit_requires_an_empty_modifier_set() {
        let bare = KeyStroke::new(KeySymbol::Digit(4), Modifiers::NONE);
        let with_ctrl = KeyStroke::new(KeySymbol::Digit(4), Modifiers::CTRL);

        assert_eq!(bare.bare_digit(), Some(4));
        assert_eq!(with_ctrl.bare_digit(), None);
        assert_eq!(
            KeyStroke::new(KeySymbol::Space, Modifiers::NONE).bare_digit(),
            None
        );
    }
}

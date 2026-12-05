//! Icons a user can pin to a scene or an audio source.
//!
//! Nerd Fonts ships more than ten thousand glyphs, which is far too many to
//! choose from in a popover. This module is the curated shortlist of stable
//! keys that go in `registry.json`. `presentation::curation` labels each key
//! for the picker and `ui::presenters::icons` names the glyph GTK resolves.
//! Keys are ours rather than Nerd Fonts', so the underlying glyph can be
//! swapped without rewriting anyone's registry.

/// One entry in the icon picker.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub(crate) struct IconChoice {
    /// Stable key persisted in `registry.json`.
    pub(crate) key: &'static str,
}

/// Icons offered for scenes and audio sources, in picker order.
///
/// One shared catalogue rather than two: a scene called "Podcast" and a source
/// called "Podcast" want the same glyph, and a single list is one list to
/// translate.
pub(crate) const ICON_CATALOGUE: [IconChoice; 30] = [
    IconChoice { key: "camera" },
    IconChoice { key: "desktop" },
    IconChoice { key: "game" },
    IconChoice { key: "film" },
    IconChoice { key: "images" },
    IconChoice { key: "television" },
    IconChoice { key: "browser" },
    IconChoice { key: "terminal" },
    IconChoice { key: "code" },
    IconChoice { key: "chat" },
    IconChoice { key: "guests" },
    IconChoice { key: "star" },
    IconChoice { key: "alert" },
    IconChoice { key: "break" },
    IconChoice { key: "countdown" },
    IconChoice { key: "start" },
    IconChoice { key: "pause" },
    IconChoice { key: "stop" },
    IconChoice { key: "settings" },
    IconChoice { key: "layers" },
    IconChoice { key: "microphone" },
    IconChoice { key: "headset" },
    IconChoice { key: "headphones" },
    IconChoice { key: "speaker" },
    IconChoice { key: "volume" },
    IconChoice { key: "music" },
    IconChoice { key: "instrument" },
    IconChoice { key: "radio" },
    IconChoice { key: "call" },
    IconChoice { key: "waveform" },
];

/// Look up a persisted icon key.
///
/// Unknown keys return `None` rather than a placeholder: a registry written by
/// a newer build, or hand-edited, should lose the icon and keep everything else.
pub(crate) fn icon_choice(key: &str) -> Option<IconChoice> {
    ICON_CATALOGUE.iter().copied().find(|icon| icon.key == key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn catalogue_keys_are_unique() {
        let keys: HashSet<&str> = ICON_CATALOGUE.iter().map(|icon| icon.key).collect();

        assert_eq!(keys.len(), ICON_CATALOGUE.len());
    }

    #[test]
    fn known_keys_resolve_and_unknown_ones_do_not() {
        assert_eq!(
            icon_choice("microphone").map(|icon| icon.key),
            Some("microphone")
        );
        assert_eq!(icon_choice("not-an-icon"), None);
        assert_eq!(icon_choice(""), None);
    }
}

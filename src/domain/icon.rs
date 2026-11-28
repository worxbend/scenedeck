//! Icons a user can pin to a scene or an audio source.
//!
//! Nerd Fonts ships more than ten thousand glyphs, which is far too many to
//! choose from in a popover. This module is the curated shortlist: a stable key
//! that goes in `registry.json` and the icon name GTK resolves.
//! `presentation::curation` labels each key for the picker. Keys are ours
//! rather than Nerd Fonts', so the underlying glyph can be swapped without
//! rewriting anyone's registry.

/// One entry in the icon picker.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct IconChoice {
    /// Stable key persisted in `registry.json`.
    pub key: &'static str,
    /// GTK icon name, resolved from the Nerd Fonts resource bundle.
    pub icon_name: &'static str,
}

/// Icons offered for scenes and audio sources, in picker order.
///
/// One shared catalogue rather than two: a scene called "Podcast" and a source
/// called "Podcast" want the same glyph, and a single list is one list to
/// translate.
pub const ICON_CATALOGUE: [IconChoice; 30] = [
    IconChoice {
        key: "camera",
        icon_name: "nf-fa-video-camera-symbolic",
    },
    IconChoice {
        key: "desktop",
        icon_name: "nf-fa-desktop-symbolic",
    },
    IconChoice {
        key: "game",
        icon_name: "nf-fa-gamepad-symbolic",
    },
    IconChoice {
        key: "film",
        icon_name: "nf-fa-film-symbolic",
    },
    IconChoice {
        key: "images",
        icon_name: "nf-fa-images-symbolic",
    },
    IconChoice {
        key: "television",
        icon_name: "nf-md-television-classic-symbolic",
    },
    IconChoice {
        key: "browser",
        icon_name: "nf-fa-globe-symbolic",
    },
    IconChoice {
        key: "terminal",
        icon_name: "nf-cod-terminal-symbolic",
    },
    IconChoice {
        key: "code",
        icon_name: "nf-cod-code-symbolic",
    },
    IconChoice {
        key: "chat",
        icon_name: "nf-fa-message-symbolic",
    },
    IconChoice {
        key: "guests",
        icon_name: "nf-fa-users-symbolic",
    },
    IconChoice {
        key: "star",
        icon_name: "nf-fa-star-symbolic",
    },
    IconChoice {
        key: "alert",
        icon_name: "nf-cod-bell-symbolic",
    },
    IconChoice {
        key: "break",
        icon_name: "nf-cod-coffee-symbolic",
    },
    IconChoice {
        key: "countdown",
        icon_name: "nf-fa-clock-o-symbolic",
    },
    IconChoice {
        key: "start",
        icon_name: "nf-cod-play-symbolic",
    },
    IconChoice {
        key: "pause",
        icon_name: "nf-fa-pause-symbolic",
    },
    IconChoice {
        key: "stop",
        icon_name: "nf-cod-stop-circle-symbolic",
    },
    IconChoice {
        key: "settings",
        icon_name: "nf-cod-gear-symbolic",
    },
    IconChoice {
        key: "layers",
        icon_name: "nf-cod-layers-symbolic",
    },
    IconChoice {
        key: "microphone",
        icon_name: "nf-fa-microphone-symbolic",
    },
    IconChoice {
        key: "headset",
        icon_name: "nf-md-microphone-variant-symbolic",
    },
    IconChoice {
        key: "headphones",
        icon_name: "nf-fa-headphones-symbolic",
    },
    IconChoice {
        key: "speaker",
        icon_name: "nf-md-speaker-symbolic",
    },
    IconChoice {
        key: "volume",
        icon_name: "nf-md-volume-high-symbolic",
    },
    IconChoice {
        key: "music",
        icon_name: "nf-fa-music-symbolic",
    },
    IconChoice {
        key: "instrument",
        icon_name: "nf-md-guitar-acoustic-symbolic",
    },
    IconChoice {
        key: "radio",
        icon_name: "nf-md-radio-symbolic",
    },
    IconChoice {
        key: "call",
        icon_name: "nf-fa-phone-symbolic",
    },
    IconChoice {
        key: "waveform",
        icon_name: "nf-md-waveform-symbolic",
    },
];

/// Look up a persisted icon key.
///
/// Unknown keys return `None` rather than a placeholder: a registry written by
/// a newer build, or hand-edited, should lose the icon and keep everything else.
pub fn icon_choice(key: &str) -> Option<IconChoice> {
    ICON_CATALOGUE.iter().copied().find(|icon| icon.key == key)
}

/// GTK icon name for a persisted key, if the key is known.
pub fn icon_name(key: &str) -> Option<&'static str> {
    icon_choice(key).map(|icon| icon.icon_name)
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
    fn catalogue_icon_names_are_unique_and_symbolic() {
        let names: HashSet<&str> = ICON_CATALOGUE.iter().map(|icon| icon.icon_name).collect();

        assert_eq!(names.len(), ICON_CATALOGUE.len());
        assert!(ICON_CATALOGUE.iter().all(|icon| {
            icon.icon_name.starts_with("nf-") && icon.icon_name.ends_with("-symbolic")
        }));
    }

    #[test]
    fn known_keys_resolve_and_unknown_ones_do_not() {
        assert_eq!(icon_name("camera"), Some("nf-fa-video-camera-symbolic"));
        assert_eq!(
            icon_choice("microphone").map(|icon| icon.key),
            Some("microphone")
        );
        assert_eq!(icon_name("not-an-icon"), None);
        assert_eq!(icon_choice(""), None);
    }
}

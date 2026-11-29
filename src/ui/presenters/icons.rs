//! Icon names for the curated scene and audio source icons.
//!
//! The domain keeps the stable keys; GTK resolves these names from the Nerd
//! Fonts resource bundle. The icon picker and the card headers both show
//! them.

use crate::domain::curation::icon::{icon_choice, IconChoice};

/// Icon shown when a scene or source has none of its own.
pub(crate) const PLACEHOLDER_ICON: &str = "image-missing-symbolic";

/// GTK icon name for a catalogue choice.
pub(crate) fn choice_icon_name(choice: IconChoice) -> &'static str {
    match choice.key {
        "camera" => "nf-fa-video-camera-symbolic",
        "desktop" => "nf-fa-desktop-symbolic",
        "game" => "nf-fa-gamepad-symbolic",
        "film" => "nf-fa-film-symbolic",
        "images" => "nf-fa-images-symbolic",
        "television" => "nf-md-television-classic-symbolic",
        "browser" => "nf-fa-globe-symbolic",
        "terminal" => "nf-cod-terminal-symbolic",
        "code" => "nf-cod-code-symbolic",
        "chat" => "nf-fa-message-symbolic",
        "guests" => "nf-fa-users-symbolic",
        "star" => "nf-fa-star-symbolic",
        "alert" => "nf-cod-bell-symbolic",
        "break" => "nf-cod-coffee-symbolic",
        "countdown" => "nf-fa-clock-o-symbolic",
        "start" => "nf-cod-play-symbolic",
        "pause" => "nf-fa-pause-symbolic",
        "stop" => "nf-cod-stop-circle-symbolic",
        "settings" => "nf-cod-gear-symbolic",
        "layers" => "nf-cod-layers-symbolic",
        "microphone" => "nf-fa-microphone-symbolic",
        "headset" => "nf-md-microphone-variant-symbolic",
        "headphones" => "nf-fa-headphones-symbolic",
        "speaker" => "nf-md-speaker-symbolic",
        "volume" => "nf-md-volume-high-symbolic",
        "music" => "nf-fa-music-symbolic",
        "instrument" => "nf-md-guitar-acoustic-symbolic",
        "radio" => "nf-md-radio-symbolic",
        "call" => "nf-fa-phone-symbolic",
        "waveform" => "nf-md-waveform-symbolic",
        // Choices come from `ICON_CATALOGUE`, and the tests below give every
        // catalogue key its own glyph, so only a hand-built choice lands here.
        _ => PLACEHOLDER_ICON,
    }
}

/// GTK icon name for a persisted key, if the key is known.
pub(crate) fn icon_name(key: &str) -> Option<&'static str> {
    icon_choice(key).map(choice_icon_name)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::domain::curation::icon::ICON_CATALOGUE;

    #[test]
    fn catalogue_icon_names_are_unique_and_symbolic() {
        let names: HashSet<&str> = ICON_CATALOGUE.into_iter().map(choice_icon_name).collect();

        assert_eq!(names.len(), ICON_CATALOGUE.len());
        assert!(names
            .iter()
            .all(|name| name.starts_with("nf-") && name.ends_with("-symbolic")));
    }

    #[test]
    fn known_keys_have_an_icon_name_and_unknown_ones_do_not() {
        assert_eq!(icon_name("camera"), Some("nf-fa-video-camera-symbolic"));
        assert_eq!(icon_name("not-an-icon"), None);
    }
}

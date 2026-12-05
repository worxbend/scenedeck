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
    match choice {
        IconChoice::Camera => "nf-fa-video-camera-symbolic",
        IconChoice::Desktop => "nf-fa-desktop-symbolic",
        IconChoice::Game => "nf-fa-gamepad-symbolic",
        IconChoice::Film => "nf-fa-film-symbolic",
        IconChoice::Images => "nf-fa-images-symbolic",
        IconChoice::Television => "nf-md-television-classic-symbolic",
        IconChoice::Browser => "nf-fa-globe-symbolic",
        IconChoice::Terminal => "nf-cod-terminal-symbolic",
        IconChoice::Code => "nf-cod-code-symbolic",
        IconChoice::Chat => "nf-fa-message-symbolic",
        IconChoice::Guests => "nf-fa-users-symbolic",
        IconChoice::Star => "nf-fa-star-symbolic",
        IconChoice::Alert => "nf-cod-bell-symbolic",
        IconChoice::Break => "nf-cod-coffee-symbolic",
        IconChoice::Countdown => "nf-fa-clock-o-symbolic",
        IconChoice::Start => "nf-cod-play-symbolic",
        IconChoice::Pause => "nf-fa-pause-symbolic",
        IconChoice::Stop => "nf-cod-stop-circle-symbolic",
        IconChoice::Settings => "nf-cod-gear-symbolic",
        IconChoice::Layers => "nf-cod-layers-symbolic",
        IconChoice::Microphone => "nf-fa-microphone-symbolic",
        IconChoice::Headset => "nf-md-microphone-variant-symbolic",
        IconChoice::Headphones => "nf-fa-headphones-symbolic",
        IconChoice::Speaker => "nf-md-speaker-symbolic",
        IconChoice::Volume => "nf-md-volume-high-symbolic",
        IconChoice::Music => "nf-fa-music-symbolic",
        IconChoice::Instrument => "nf-md-guitar-acoustic-symbolic",
        IconChoice::Radio => "nf-md-radio-symbolic",
        IconChoice::Call => "nf-fa-phone-symbolic",
        IconChoice::Waveform => "nf-md-waveform-symbolic",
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

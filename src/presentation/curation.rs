//! Labels for the Show curation context: the scene and audio source icons.

use i18n_embed_fl::fl;

use super::LocalizedLabel;
use crate::domain::curation::icon::IconChoice;
use crate::infra::i18n::LANGUAGE_LOADER;

impl LocalizedLabel for IconChoice {
    fn label(&self) -> String {
        icon_label(self.key)
    }
}

/// User-facing name for one catalogue key.
fn icon_label(key: &str) -> String {
    match key {
        "camera" => fl!(LANGUAGE_LOADER, "icon-camera"),
        "desktop" => fl!(LANGUAGE_LOADER, "icon-desktop"),
        "game" => fl!(LANGUAGE_LOADER, "icon-game"),
        "film" => fl!(LANGUAGE_LOADER, "icon-film"),
        "images" => fl!(LANGUAGE_LOADER, "icon-images"),
        "television" => fl!(LANGUAGE_LOADER, "icon-television"),
        "browser" => fl!(LANGUAGE_LOADER, "icon-browser"),
        "terminal" => fl!(LANGUAGE_LOADER, "icon-terminal"),
        "code" => fl!(LANGUAGE_LOADER, "icon-code"),
        "chat" => fl!(LANGUAGE_LOADER, "icon-chat"),
        "guests" => fl!(LANGUAGE_LOADER, "icon-guests"),
        "star" => fl!(LANGUAGE_LOADER, "icon-star"),
        "alert" => fl!(LANGUAGE_LOADER, "icon-alert"),
        "break" => fl!(LANGUAGE_LOADER, "icon-break"),
        "countdown" => fl!(LANGUAGE_LOADER, "icon-countdown"),
        "start" => fl!(LANGUAGE_LOADER, "icon-start"),
        "pause" => fl!(LANGUAGE_LOADER, "icon-pause"),
        "stop" => fl!(LANGUAGE_LOADER, "icon-stop"),
        "settings" => fl!(LANGUAGE_LOADER, "icon-settings"),
        "layers" => fl!(LANGUAGE_LOADER, "icon-layers"),
        "microphone" => fl!(LANGUAGE_LOADER, "icon-microphone"),
        "headset" => fl!(LANGUAGE_LOADER, "icon-headset"),
        "headphones" => fl!(LANGUAGE_LOADER, "icon-headphones"),
        "speaker" => fl!(LANGUAGE_LOADER, "icon-speaker"),
        "volume" => fl!(LANGUAGE_LOADER, "icon-volume"),
        "music" => fl!(LANGUAGE_LOADER, "icon-music"),
        "instrument" => fl!(LANGUAGE_LOADER, "icon-instrument"),
        "radio" => fl!(LANGUAGE_LOADER, "icon-radio"),
        "call" => fl!(LANGUAGE_LOADER, "icon-call"),
        "waveform" => fl!(LANGUAGE_LOADER, "icon-waveform"),
        _ => fl!(LANGUAGE_LOADER, "icon-none"),
    }
}

/// Label for the picker entry that clears the icon.
pub(crate) fn no_icon_label() -> String {
    fl!(LANGUAGE_LOADER, "icon-none")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::curation::icon::ICON_CATALOGUE;
    use std::collections::HashSet;

    #[test]
    fn every_key_has_its_own_label() {
        let labels: HashSet<String> = ICON_CATALOGUE.iter().map(|icon| icon.label()).collect();

        assert_eq!(
            labels.len(),
            ICON_CATALOGUE.len(),
            "two icons share a label, so the picker would be ambiguous"
        );
        assert!(
            !labels.contains(&no_icon_label()),
            "an icon must not be labelled as no icon"
        );
    }
}

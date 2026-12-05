//! Labels for the Show curation context: the scene and audio source icons.

use crate::fl;

use super::LocalizedLabel;
use crate::domain::curation::icon::IconChoice;
use crate::infra::i18n::LANGUAGE_LOADER;

impl LocalizedLabel for IconChoice {
    fn label(&self) -> String {
        match self {
            Self::Camera => fl!(LANGUAGE_LOADER, "icon-camera"),
            Self::Desktop => fl!(LANGUAGE_LOADER, "icon-desktop"),
            Self::Game => fl!(LANGUAGE_LOADER, "icon-game"),
            Self::Film => fl!(LANGUAGE_LOADER, "icon-film"),
            Self::Images => fl!(LANGUAGE_LOADER, "icon-images"),
            Self::Television => fl!(LANGUAGE_LOADER, "icon-television"),
            Self::Browser => fl!(LANGUAGE_LOADER, "icon-browser"),
            Self::Terminal => fl!(LANGUAGE_LOADER, "icon-terminal"),
            Self::Code => fl!(LANGUAGE_LOADER, "icon-code"),
            Self::Chat => fl!(LANGUAGE_LOADER, "icon-chat"),
            Self::Guests => fl!(LANGUAGE_LOADER, "icon-guests"),
            Self::Star => fl!(LANGUAGE_LOADER, "icon-star"),
            Self::Alert => fl!(LANGUAGE_LOADER, "icon-alert"),
            Self::Break => fl!(LANGUAGE_LOADER, "icon-break"),
            Self::Countdown => fl!(LANGUAGE_LOADER, "icon-countdown"),
            Self::Start => fl!(LANGUAGE_LOADER, "icon-start"),
            Self::Pause => fl!(LANGUAGE_LOADER, "icon-pause"),
            Self::Stop => fl!(LANGUAGE_LOADER, "icon-stop"),
            Self::Settings => fl!(LANGUAGE_LOADER, "icon-settings"),
            Self::Layers => fl!(LANGUAGE_LOADER, "icon-layers"),
            Self::Microphone => fl!(LANGUAGE_LOADER, "icon-microphone"),
            Self::Headset => fl!(LANGUAGE_LOADER, "icon-headset"),
            Self::Headphones => fl!(LANGUAGE_LOADER, "icon-headphones"),
            Self::Speaker => fl!(LANGUAGE_LOADER, "icon-speaker"),
            Self::Volume => fl!(LANGUAGE_LOADER, "icon-volume"),
            Self::Music => fl!(LANGUAGE_LOADER, "icon-music"),
            Self::Instrument => fl!(LANGUAGE_LOADER, "icon-instrument"),
            Self::Radio => fl!(LANGUAGE_LOADER, "icon-radio"),
            Self::Call => fl!(LANGUAGE_LOADER, "icon-call"),
            Self::Waveform => fl!(LANGUAGE_LOADER, "icon-waveform"),
        }
    }
}

/// Label for the picker entry that clears the icon.
pub(crate) fn no_icon_label() -> String {
    fl!(LANGUAGE_LOADER, "icon-none")
}

/// Favorite mark and tag list for one inventory scene row.
pub(crate) fn scene_curation_label(favorite: bool, tags: &[String]) -> String {
    let tags = tags.join(", ");
    match (favorite, tags.is_empty()) {
        (false, _) => tags,
        (true, true) => fl!(LANGUAGE_LOADER, "inventory-scene-favorite"),
        (true, false) => fl!(
            LANGUAGE_LOADER,
            "inventory-curation-summary",
            favorite = fl!(LANGUAGE_LOADER, "inventory-scene-favorite"),
            tags = tags
        ),
    }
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

    #[test]
    fn scene_row_joins_a_favorite_with_its_tags() {
        assert_eq!(scene_curation_label(false, &[]), "");
        assert_eq!(scene_curation_label(true, &[]), "Favorite");
        assert_eq!(scene_curation_label(false, &["News".into()]), "News");
        assert_eq!(
            scene_curation_label(true, &["News".into(), "Live".into()]),
            "Favorite · News, Live"
        );
    }
}

//! Icons a user can pin to a scene or an audio source.
//!
//! Nerd Fonts ships more than ten thousand glyphs, which is far too many to
//! choose from in a popover. This module is the curated shortlist of stable
//! keys that go in `registry.json`. `presentation::curation` labels each key
//! for the picker and `ui::presenters::icons` names the glyph GTK resolves.
//! Keys are ours rather than Nerd Fonts', so the underlying glyph can be
//! swapped without rewriting anyone's registry.

/// One entry in the icon picker.
///
/// The catalogue is closed. A persisted key this build does not know stays a
/// string in storage and resolves to [`None`](icon_choice), so a newer
/// build's icon is dropped on display and kept on the next save.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub(crate) enum IconChoice {
    Camera,
    Desktop,
    Game,
    Film,
    Images,
    Television,
    Browser,
    Terminal,
    Code,
    Chat,
    Guests,
    Star,
    Alert,
    Break,
    Countdown,
    Start,
    Pause,
    Stop,
    Settings,
    Layers,
    Microphone,
    Headset,
    Headphones,
    Speaker,
    Volume,
    Music,
    Instrument,
    Radio,
    Call,
    Waveform,
}

impl IconChoice {
    /// Every catalogue entry, in picker order.
    pub(crate) const ALL: [Self; 30] = [
        Self::Camera,
        Self::Desktop,
        Self::Game,
        Self::Film,
        Self::Images,
        Self::Television,
        Self::Browser,
        Self::Terminal,
        Self::Code,
        Self::Chat,
        Self::Guests,
        Self::Star,
        Self::Alert,
        Self::Break,
        Self::Countdown,
        Self::Start,
        Self::Pause,
        Self::Stop,
        Self::Settings,
        Self::Layers,
        Self::Microphone,
        Self::Headset,
        Self::Headphones,
        Self::Speaker,
        Self::Volume,
        Self::Music,
        Self::Instrument,
        Self::Radio,
        Self::Call,
        Self::Waveform,
    ];

    /// Stable key persisted in `registry.json`.
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Camera => "camera",
            Self::Desktop => "desktop",
            Self::Game => "game",
            Self::Film => "film",
            Self::Images => "images",
            Self::Television => "television",
            Self::Browser => "browser",
            Self::Terminal => "terminal",
            Self::Code => "code",
            Self::Chat => "chat",
            Self::Guests => "guests",
            Self::Star => "star",
            Self::Alert => "alert",
            Self::Break => "break",
            Self::Countdown => "countdown",
            Self::Start => "start",
            Self::Pause => "pause",
            Self::Stop => "stop",
            Self::Settings => "settings",
            Self::Layers => "layers",
            Self::Microphone => "microphone",
            Self::Headset => "headset",
            Self::Headphones => "headphones",
            Self::Speaker => "speaker",
            Self::Volume => "volume",
            Self::Music => "music",
            Self::Instrument => "instrument",
            Self::Radio => "radio",
            Self::Call => "call",
            Self::Waveform => "waveform",
        }
    }
}

/// Icons offered for scenes and audio sources, in picker order.
///
/// One shared catalogue rather than two: a scene called "Podcast" and a source
/// called "Podcast" want the same glyph, and a single list is one list to
/// translate.
pub(crate) const ICON_CATALOGUE: [IconChoice; 30] = IconChoice::ALL;

/// Look up a persisted icon key.
///
/// Unknown keys return `None` rather than a placeholder: a registry written by
/// a newer build, or hand-edited, should lose the icon and keep everything else.
pub(crate) fn icon_choice(key: &str) -> Option<IconChoice> {
    ICON_CATALOGUE.into_iter().find(|icon| icon.as_str() == key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn catalogue_keys_are_unique() {
        let keys: HashSet<&str> = ICON_CATALOGUE.iter().map(|icon| icon.as_str()).collect();

        assert_eq!(keys.len(), ICON_CATALOGUE.len());
    }

    #[test]
    fn known_keys_resolve_and_unknown_ones_do_not() {
        assert_eq!(
            icon_choice("microphone").map(IconChoice::as_str),
            Some("microphone")
        );
        assert_eq!(icon_choice("not-an-icon"), None);
        assert_eq!(icon_choice(""), None);
    }
}

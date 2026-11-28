//! Labels for the Audio context: source scopes, mixer modes and
//! mixer groupings.

use i18n_embed_fl::fl;

use super::LocalizedLabel;
use crate::domain::audio::AudioSourceScope;
use crate::domain::mixer::{MixerGrouping, MixerMode};
use crate::infra::i18n::LANGUAGE_LOADER;

impl LocalizedLabel for AudioSourceScope {
    fn label(&self) -> String {
        match self {
            Self::Global => fl!(LANGUAGE_LOADER, "audio-scope-global"),
            Self::ActiveScene => fl!(LANGUAGE_LOADER, "audio-scope-active"),
            Self::NestedScene => fl!(LANGUAGE_LOADER, "audio-scope-nested"),
            Self::Group => fl!(LANGUAGE_LOADER, "audio-scope-group"),
        }
    }
}

impl LocalizedLabel for MixerMode {
    fn label(&self) -> String {
        match self {
            Self::ActiveScene => fl!(LANGUAGE_LOADER, "mixer-mode-active"),
            Self::SelectedScene => fl!(LANGUAGE_LOADER, "mixer-mode-selected"),
            Self::PinnedScene => fl!(LANGUAGE_LOADER, "mixer-mode-pinned"),
        }
    }
}

/// What the Mixer page shows in a mode, for its controls group.
pub(crate) fn mixer_mode_description(mode: MixerMode) -> String {
    match mode {
        MixerMode::ActiveScene => fl!(LANGUAGE_LOADER, "mixer-mode-active-desc"),
        MixerMode::SelectedScene => fl!(LANGUAGE_LOADER, "mixer-mode-selected-desc"),
        MixerMode::PinnedScene => fl!(LANGUAGE_LOADER, "mixer-mode-pinned-desc"),
    }
}

impl LocalizedLabel for MixerGrouping {
    fn label(&self) -> String {
        match self {
            Self::Scope => fl!(LANGUAGE_LOADER, "mixer-grouping-scope"),
            Self::ScenePath => fl!(LANGUAGE_LOADER, "mixer-grouping-scene-path"),
            Self::None => fl!(LANGUAGE_LOADER, "mixer-grouping-none"),
        }
    }
}

//! Labels for the Audio context: source scopes.

use i18n_embed_fl::fl;

use super::LocalizedLabel;
use crate::domain::audio::AudioSourceScope;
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

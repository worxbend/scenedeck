//! Labels for the Outputs context: stream and record.

use i18n_embed_fl::fl;

use super::LocalizedLabel;
use crate::domain::outputs::output::{OutputKind, OutputRunState};
use crate::infra::i18n::LANGUAGE_LOADER;

impl LocalizedLabel for OutputKind {
    fn label(&self) -> String {
        match self {
            Self::Stream => fl!(LANGUAGE_LOADER, "window-output-kind-stream"),
            Self::Record => fl!(LANGUAGE_LOADER, "window-output-kind-record"),
        }
    }
}

impl LocalizedLabel for OutputRunState {
    fn label(&self) -> String {
        match self {
            Self::Inactive => fl!(LANGUAGE_LOADER, "output-state-inactive"),
            Self::Starting => fl!(LANGUAGE_LOADER, "output-state-starting"),
            Self::Active => fl!(LANGUAGE_LOADER, "output-state-active"),
            Self::Stopping => fl!(LANGUAGE_LOADER, "output-state-stopping"),
            Self::Reconnecting => fl!(LANGUAGE_LOADER, "output-state-reconnecting"),
            Self::Paused => fl!(LANGUAGE_LOADER, "output-state-paused"),
            Self::Unknown => fl!(LANGUAGE_LOADER, "output-state-unknown"),
        }
    }
}

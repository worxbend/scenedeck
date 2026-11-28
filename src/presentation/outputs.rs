//! Labels for the Outputs context: stream and record.

use i18n_embed_fl::fl;

use super::LocalizedLabel;
use crate::domain::output::OutputKind;
use crate::infra::i18n::LANGUAGE_LOADER;

impl LocalizedLabel for OutputKind {
    fn label(&self) -> String {
        match self {
            Self::Stream => fl!(LANGUAGE_LOADER, "window-output-kind-stream"),
            Self::Record => fl!(LANGUAGE_LOADER, "window-output-kind-record"),
        }
    }
}

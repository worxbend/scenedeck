//! Labels for the Session context: the OBS connection status.

use i18n_embed_fl::fl;

use super::LocalizedLabel;
use crate::domain::connection::status::ObsStatus;
use crate::infra::i18n::LANGUAGE_LOADER;

impl LocalizedLabel for ObsStatus {
    fn label(&self) -> String {
        match self {
            Self::Disconnected => fl!(LANGUAGE_LOADER, "obs-status-disconnected"),
            Self::Connecting => fl!(LANGUAGE_LOADER, "obs-status-connecting"),
            Self::Connected { .. } => fl!(LANGUAGE_LOADER, "obs-status-connected"),
            Self::Error(_) => fl!(LANGUAGE_LOADER, "obs-status-error"),
        }
    }
}

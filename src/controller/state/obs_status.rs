//! OBS WebSocket connection status, as `AppState` tracks it.

use crate::infra::i18n::LANGUAGE_LOADER;
use i18n_embed_fl::fl;

#[derive(Debug, Clone, PartialEq)]
pub enum ObsStatus {
    Disconnected,
    Connecting,
    Connected { obs_version: String },
    Error(String),
}

impl ObsStatus {
    pub const fn is_connected(&self) -> bool {
        matches!(self, Self::Connected { .. })
    }

    pub fn label(&self) -> String {
        match self {
            Self::Disconnected => fl!(LANGUAGE_LOADER, "obs-status-disconnected"),
            Self::Connecting => fl!(LANGUAGE_LOADER, "obs-status-connecting"),
            Self::Connected { .. } => fl!(LANGUAGE_LOADER, "obs-status-connected"),
            Self::Error(_) => fl!(LANGUAGE_LOADER, "obs-status-error"),
        }
    }

    pub fn css_class(&self) -> &'static str {
        match self {
            Self::Disconnected => "obs-disconnected",
            Self::Connecting => "obs-connecting",
            Self::Connected { .. } => "obs-connected",
            Self::Error(_) => "obs-error",
        }
    }
}

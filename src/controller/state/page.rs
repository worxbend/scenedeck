//! The content pages the main window can show.

use crate::infra::i18n::LANGUAGE_LOADER;
use i18n_embed_fl::fl;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Live,
    Sources,
    Mixer,
    Graph,
    Inventory,
    Doctor,
    Settings,
    /// Onboarding guide and feature reference.
    Help,
    /// Live streaming telemetry.
    Stats,
}

impl Page {
    /// Every page, in sidebar order. Sources, which the sidebar leaves out,
    /// follows Live.
    pub const ALL: [Page; 9] = [
        Self::Live,
        Self::Sources,
        Self::Mixer,
        Self::Stats,
        Self::Inventory,
        Self::Graph,
        Self::Doctor,
        Self::Settings,
        Self::Help,
    ];

    pub fn title(self) -> String {
        match self {
            Self::Live => fl!(LANGUAGE_LOADER, "page-live"),
            Self::Sources => fl!(LANGUAGE_LOADER, "sources-title"),
            Self::Mixer => fl!(LANGUAGE_LOADER, "page-mixer"),
            Self::Graph => fl!(LANGUAGE_LOADER, "page-graph"),
            Self::Inventory => fl!(LANGUAGE_LOADER, "page-inventory"),
            Self::Doctor => fl!(LANGUAGE_LOADER, "page-doctor"),
            Self::Settings => fl!(LANGUAGE_LOADER, "page-settings"),
            Self::Help => fl!(LANGUAGE_LOADER, "page-help"),
            Self::Stats => fl!(LANGUAGE_LOADER, "page-stats"),
        }
    }
}

//! What the operator expects to be ready before going live.

use crate::domain::{
    diagnostics::observation::LOW_DISK_FLOOR_MIB,
    kernel::identity::{InputRef, SceneRef},
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct PreflightPlan {
    pub(crate) expected_collection: String,
    pub(crate) required_scenes: Vec<SceneRef>,
    pub(crate) check_microphone: bool,
    pub(crate) microphone: Option<InputRef>,
    /// None explicitly skips the recording-space check; zero is invalid.
    pub(crate) minimum_disk_mib: Option<u64>,
    pub(crate) manual_items: Vec<String>,
    pub(crate) review_before_output: bool,
}

impl Default for PreflightPlan {
    fn default() -> Self {
        Self {
            expected_collection: String::new(),
            required_scenes: Vec::new(),
            check_microphone: true,
            microphone: None,
            minimum_disk_mib: Some(LOW_DISK_FLOOR_MIB),
            manual_items: Vec::new(),
            review_before_output: false,
        }
    }
}

impl PreflightPlan {
    /// The scene collection the plan expects; `None` when it names none.
    pub(crate) fn collection_expectation(&self) -> Option<&str> {
        Some(self.expected_collection.as_str()).filter(|name| !name.is_empty())
    }

    /// Longest expected collection name the editor accepts, in characters.
    pub(super) const COLLECTION_MAX_CHARS: usize = 256;
    /// Most manual checklist items the editor accepts.
    pub(super) const MANUAL_ITEM_LIMIT: usize = 50;
    /// Longest manual checklist item the editor accepts, in characters.
    pub(super) const MANUAL_ITEM_MAX_CHARS: usize = 200;

    /// Whether the operator-typed text stays within the editor's caps.
    ///
    /// The caps keep a saved plan far below the config file's size limit, so
    /// one oversized paste cannot make every later config save fail. Loading
    /// does not ask: a plan saved before the caps existed still loads.
    pub(crate) fn fits_text_caps(&self) -> bool {
        let fits = |text: &str, max_chars| text.chars().count() <= max_chars;
        fits(&self.expected_collection, Self::COLLECTION_MAX_CHARS)
            && self.manual_items.len() <= Self::MANUAL_ITEM_LIMIT
            && self
                .manual_items
                .iter()
                .all(|item| fits(item, Self::MANUAL_ITEM_MAX_CHARS))
    }
}

/// An expectation follows the connected production, not the OBS collection picker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SavedPreflight {
    pub(crate) connection: String,
    pub(crate) endpoint: String,
    pub(crate) plan: PreflightPlan,
}

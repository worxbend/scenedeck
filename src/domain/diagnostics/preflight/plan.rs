//! What the operator expects to be ready before going live.

use crate::domain::workspace::operator_action::ActionTarget;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct PreflightPlan {
    pub expected_collection: String,
    pub required_scenes: Vec<ActionTarget>,
    pub check_microphone: bool,
    pub microphone: Option<ActionTarget>,
    /// None explicitly skips the recording-space check; zero is invalid.
    pub minimum_disk_mib: Option<u64>,
    pub manual_items: Vec<String>,
    pub review_before_output: bool,
}

impl Default for PreflightPlan {
    fn default() -> Self {
        Self {
            expected_collection: String::new(),
            required_scenes: Vec::new(),
            check_microphone: true,
            microphone: None,
            minimum_disk_mib: Some(1024),
            manual_items: Vec::new(),
            review_before_output: false,
        }
    }
}

/// An expectation follows the connected production, not the OBS collection picker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SavedPreflight {
    pub connection: String,
    pub endpoint: String,
    pub plan: PreflightPlan,
}

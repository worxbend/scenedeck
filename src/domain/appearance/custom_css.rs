//! Whether a user stylesheet is on, and which files it reads.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CustomCssPreference {
    #[serde(default)]
    pub(crate) enabled: bool,
    #[serde(default)]
    pub(crate) light_path: Option<PathBuf>,
    #[serde(default)]
    pub(crate) dark_path: Option<PathBuf>,
    #[serde(default, rename = "path", skip_serializing)]
    pub(in crate::domain::appearance) legacy_path: Option<PathBuf>,
}

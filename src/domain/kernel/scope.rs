//! The production scope a command or read is bound to.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProductionScope {
    pub(crate) endpoint: String,
    pub(crate) collection: String,
}

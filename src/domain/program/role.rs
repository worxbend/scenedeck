//! Scene role classification used by Live, Inventory, Graph, and Doctor.

use serde::{Deserialize, Serialize};

/// Local classification assigned to an OBS scene.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum SceneRole {
    /// Live-switchable program scene.
    Primary,
    /// Valid scene hidden from Live by default.
    Secondary,
    /// Reusable nested scene intended as a building block.
    Module,
    /// Source-wrapper scene that should remain a leaf in the graph.
    #[default]
    Raw,
    /// Temporary test scene that should not be on a live path.
    Debug,
    /// Preserved scene excluded from active workflows.
    Archive,
}

impl SceneRole {
    /// Stable display order used by role selectors and summaries.
    pub(crate) const ALL: [Self; 6] = [
        Self::Primary,
        Self::Secondary,
        Self::Module,
        Self::Raw,
        Self::Debug,
        Self::Archive,
    ];

    /// Parse the lowercase policy key used by config and registry files.
    pub(crate) const fn from_rule_key(key: &str) -> Option<Self> {
        match key.as_bytes() {
            b"primary" => Some(Self::Primary),
            b"secondary" => Some(Self::Secondary),
            b"module" => Some(Self::Module),
            b"raw" => Some(Self::Raw),
            b"debug" => Some(Self::Debug),
            b"archive" => Some(Self::Archive),
            _ => None,
        }
    }

    /// Whether this role is directly switchable from the Live page.
    pub(crate) const fn is_live_switchable(self) -> bool {
        matches!(self, Self::Primary)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The serde spelling and `from_rule_key` are two hand-written tables over
    /// the same set of names, and nothing else ties them together. Deleting
    /// `rule_key` removed a third copy; this keeps the surviving two honest, so
    /// adding a role without teaching `from_rule_key` about it fails here
    /// rather than silently dropping the role when `registry.json` is read.
    #[test]
    fn every_role_parses_back_from_its_serialized_spelling() {
        for role in SceneRole::ALL {
            let json = serde_json::to_string(&role).expect("serialize");
            assert_eq!(SceneRole::from_rule_key(json.trim_matches('"')), Some(role));
        }
    }
}

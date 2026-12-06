//! Stored role keys become the typed graph policy.
//!
//! Empty allow-lists keep SceneDeck's built-in architecture defaults.
//! Non-empty allow-lists replace the matching default list. Forbidden edges
//! are added to the built-in forbidden pairs. Unknown role keys are ignored
//! and logged so hand-edited registries remain recoverable.

use super::RuleConfig;
use crate::domain::curation::show_curation::ShowCuration;
use crate::domain::program::policy::GraphDependencyPolicy;

impl RuleConfig {
    /// Convert string role keys into a typed graph policy.
    pub fn policy(&self) -> GraphDependencyPolicy {
        ShowCuration::graph_policy(
            &self.primary_can_depend_on,
            &self.module_can_depend_on,
            &self.forbidden_edges,
        )
    }
}

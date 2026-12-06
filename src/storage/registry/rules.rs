//! Stored role keys become the typed graph policy.
//!
//! Empty allow-lists keep SceneDeck's built-in architecture defaults.
//! Non-empty allow-lists replace the matching default list. Forbidden edges
//! are added to the built-in forbidden pairs. Unknown role keys are ignored
//! and logged so hand-edited registries remain recoverable.

use super::RuleConfig;
use crate::domain::program::policy::GraphDependencyPolicy;
use crate::domain::program::role::SceneRole;

impl RuleConfig {
    /// Convert string role keys into a typed graph policy.
    pub fn policy(&self) -> GraphDependencyPolicy {
        let mut policy = GraphDependencyPolicy::default();

        let primary_can_depend_on = parse_role_list(&self.primary_can_depend_on);
        if !primary_can_depend_on.is_empty() {
            policy = policy.with_primary_can_depend_on(primary_can_depend_on);
        }

        let module_can_depend_on = parse_role_list(&self.module_can_depend_on);
        if !module_can_depend_on.is_empty() {
            policy = policy.with_module_can_depend_on(module_can_depend_on);
        }

        for [from_key, to_key] in &self.forbidden_edges {
            match (from_key.parse::<SceneRole>(), to_key.parse::<SceneRole>()) {
                (Ok(from), Ok(to)) => {
                    policy = policy.forbid(from, to);
                }
                _ => {
                    tracing::warn!(
                        from = from_key.as_str(),
                        to = to_key.as_str(),
                        "ignoring registry rule with unknown scene role"
                    );
                }
            }
        }

        policy
    }
}

fn parse_role_list(keys: &[String]) -> Vec<SceneRole> {
    keys.iter()
        .filter_map(|key| match key.parse::<SceneRole>() {
            Ok(role) => Some(role),
            Err(_) => {
                tracing::warn!(key, "ignoring registry rule with unknown scene role");
                None
            }
        })
        .collect()
}

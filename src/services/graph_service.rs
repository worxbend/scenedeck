//! Forwarder kept for one commit: edge classification now lives on
//! `GraphDependencyPolicy::classify`.

use crate::domain::program::graph::EdgeStatus;
use crate::domain::program::policy::GraphDependencyPolicy;
use crate::domain::program::role::SceneRole;

/// Classify a single dependency edge `from → to` against the policy.
pub fn classify_edge(
    from: Option<SceneRole>,
    to: Option<SceneRole>,
    policy: &GraphDependencyPolicy,
) -> EdgeStatus {
    policy.classify(from, to)
}

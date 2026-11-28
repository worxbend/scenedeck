//! Domain-facing scene registry metadata.
//!
//! Storage modules own the serialized registry format. Application services
//! consume this snapshot so diagnostics and validation do not depend on JSON or
//! YAML adapter structs.

use std::collections::BTreeMap;

use crate::domain::kernel::identity::SceneName;
use crate::domain::role::SceneRole;

// Path from before the program context. P4-T13 moves the remaining callers to
// program::policy and deletes this.
pub use crate::domain::program::policy::GraphDependencyPolicy;
#[cfg(test)]
pub use crate::domain::program::policy::RoleDependency;

/// Local metadata assigned to an OBS scene.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SceneMetadata {
    /// Scene role used by Live, Doctor, and graph validation.
    pub role: SceneRole,
    /// Free-form labels reserved for user workflows and future filters.
    pub tags: Vec<String>,
    /// Protected scenes are expected to be building blocks, not live switches.
    pub protected: bool,
}

/// Immutable registry snapshot used by application services.
///
/// Scenes iterate in scene-id order, so every consumer sees the same order on
/// every launch.
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub struct SceneRegistrySnapshot {
    scenes: BTreeMap<SceneName, SceneMetadata>,
    graph_policy: GraphDependencyPolicy,
}

impl SceneRegistrySnapshot {
    /// Create an immutable registry snapshot from typed metadata and policy.
    pub fn new(
        scenes: BTreeMap<SceneName, SceneMetadata>,
        graph_policy: GraphDependencyPolicy,
    ) -> Self {
        Self {
            scenes,
            graph_policy,
        }
    }

    /// Metadata for a scene id, if it has a registry entry.
    pub fn scene_metadata(&self, scene: &str) -> Option<&SceneMetadata> {
        self.scenes.get(scene)
    }

    /// Role for a scene id, if it has a registry entry.
    pub fn scene_role(&self, scene: &str) -> Option<SceneRole> {
        self.scene_metadata(scene).map(|metadata| metadata.role)
    }

    /// Whether the registry contains metadata for `scene`.
    pub fn contains_scene(&self, scene: &str) -> bool {
        self.scenes.contains_key(scene)
    }

    /// Iterate all registered scenes and their metadata in scene-id order.
    pub fn scenes(&self) -> impl Iterator<Item = (&SceneName, &SceneMetadata)> {
        self.scenes.iter()
    }

    /// Graph dependency policy associated with this snapshot.
    pub const fn graph_policy(&self) -> &GraphDependencyPolicy {
        &self.graph_policy
    }
}

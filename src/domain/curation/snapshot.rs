//! Domain-facing scene registry metadata.
//!
//! Storage modules own the serialized registry format. Application services
//! consume this snapshot so diagnostics and validation do not depend on JSON or
//! YAML adapter structs.

use std::collections::BTreeMap;

use crate::domain::kernel::identity::SceneName;
use crate::domain::program::policy::GraphDependencyPolicy;
use crate::domain::program::role::SceneRole;
use crate::domain::program::scene::SceneInventory;

/// Local metadata assigned to an OBS scene.
#[derive(Debug, Clone, Eq, PartialEq)]
pub(crate) struct SceneMetadata {
    /// Scene role used by Live, Doctor, and graph validation.
    pub(crate) role: SceneRole,
    /// Free-form labels reserved for user workflows and future filters.
    pub(crate) tags: Vec<String>,
    /// Protected scenes are expected to be building blocks, not live switches.
    pub(crate) protected: bool,
}

/// Immutable registry snapshot used by application services.
///
/// Scenes iterate in scene-id order, so every consumer sees the same order on
/// every launch.
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub(crate) struct SceneRegistrySnapshot {
    scenes: BTreeMap<SceneName, SceneMetadata>,
    graph_policy: GraphDependencyPolicy,
}

impl SceneRegistrySnapshot {
    /// Create an immutable registry snapshot from typed metadata and policy.
    pub(crate) fn new(
        scenes: BTreeMap<SceneName, SceneMetadata>,
        graph_policy: GraphDependencyPolicy,
    ) -> Self {
        Self {
            scenes,
            graph_policy,
        }
    }

    /// Metadata for a scene id, if it has a registry entry.
    fn scene_metadata(&self, scene: &str) -> Option<&SceneMetadata> {
        self.scenes.get(scene)
    }

    /// Role for a scene id, if it has a registry entry.
    pub(crate) fn scene_role(&self, scene: &str) -> Option<SceneRole> {
        self.scene_metadata(scene).map(|metadata| metadata.role)
    }

    /// Whether the registry contains metadata for `scene`.
    pub(crate) fn contains_scene(&self, scene: &str) -> bool {
        self.scenes.contains_key(scene)
    }

    /// Iterate all registered scenes and their metadata in scene-name order.
    pub(crate) fn scenes(&self) -> impl Iterator<Item = (&SceneName, &SceneMetadata)> {
        self.scenes.iter()
    }

    /// Curated scene names the OBS inventory does not list, in scene-name order.
    ///
    /// A missing scene is metadata whose scene is gone. Retained identities
    /// stay in storage; this snapshot does not carry them.
    pub(crate) fn missing_scenes<'a>(&'a self, inventory: &SceneInventory) -> Vec<&'a SceneName> {
        self.scenes
            .keys()
            .filter(|name| !inventory.scenes.iter().any(|scene| &scene.id == *name))
            .collect()
    }

    /// Graph dependency policy associated with this snapshot.
    pub(crate) const fn graph_policy(&self) -> &GraphDependencyPolicy {
        &self.graph_policy
    }
}

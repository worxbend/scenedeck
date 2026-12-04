//! The scene list OBS reported for the bound collection.

use super::{AppState, TopologyStatus};
use crate::domain::kernel::identity::SceneName;
use crate::domain::program::{graph::SceneGraph, scene::SceneInventory};
use crate::domain::revision::Revision;

pub(super) fn previous_scene_for_inventory_update(
    old_current: Option<&str>,
    old_previous: Option<&str>,
    new_current: Option<&str>,
) -> Option<SceneName> {
    match (old_current, new_current) {
        (Some(old), Some(new)) if old != new => Some(old.into()),
        _ => old_previous.map(SceneName::from),
    }
}

impl AppState {
    /// Keep Previous across same-scene readbacks; a Program change also
    /// invalidates the active-scene audio list.
    pub fn apply_scene_inventory(&mut self, mut inventory: SceneInventory) {
        inventory.previous_id = previous_scene_for_inventory_update(
            self.scene_inventory.current_id.as_deref(),
            self.scene_inventory.previous_id.as_deref(),
            inventory.current_id.as_deref(),
        );
        if self.scene_inventory.current_id != inventory.current_id {
            self.invalidate_active_audio();
        }
        self.scene_inventory = inventory;
        self.scene_inventory_observed = true;
    }

    /// Whether OBS reported the bound collection's scene list yet. Until it
    /// has, an empty `scene_inventory` means "not read", not "no scenes".
    pub fn scene_inventory_observed(&self) -> bool {
        self.scene_inventory_observed
    }

    /// Forget the retired collection's scene list, the evidence it was read
    /// and the topology read from it.
    pub(super) fn forget_scene_list(&mut self) {
        self.scene_inventory = SceneInventory::default();
        self.scene_inventory_observed = false;
        self.scene_graph = SceneGraph::default();
        self.topology_status = TopologyStatus::Missing;
        self.topology_revision = Revision::default();
    }
}

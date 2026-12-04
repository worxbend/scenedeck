//! The scene list OBS reported for the bound collection.

use super::AppState;
use crate::domain::kernel::identity::SceneName;
use crate::domain::program::scene::SceneInventory;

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
    }
}

//! Scene inventory state normalized from OBS.

use crate::domain::kernel::identity::{ObsIdentified, SceneName};

/// OBS scene identity. The id is the user-visible name OBS reports
/// (`sceneName`); OBS has no separate display name for scenes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Scene {
    /// Current OBS scene name.
    pub(crate) id: SceneName,
    /// Persistent OBS identity, when the server supplies a non-nil UUID.
    pub(crate) uuid: Option<String>,
}

impl ObsIdentified for Scene {
    fn obs_name(&self) -> &str {
        &self.id
    }

    fn obs_uuid(&self) -> Option<&str> {
        self.uuid.as_deref()
    }
}

/// Full scene list plus the currently active scene.
#[derive(Debug, Default, Clone)]
pub(crate) struct SceneInventory {
    /// OBS scenes in switcher order.
    pub(crate) scenes: Vec<Scene>,
    /// Currently active program scene id, if OBS has reported one.
    pub(crate) current_id: Option<SceneName>,
    pub(crate) previous_id: Option<SceneName>,
}

impl SceneInventory {
    pub(crate) fn set_current_scene(&mut self, scene_id: SceneName) {
        if self.current_id.as_ref() != Some(&scene_id) {
            self.previous_id = self.current_id.replace(scene_id);
        }
    }
}

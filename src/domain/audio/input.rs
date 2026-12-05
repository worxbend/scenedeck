//! Audio inputs as OBS reports them: identity, scope, mute and gain.

use crate::domain::audio::gain::{Decibels, LinearGain};
use crate::domain::kernel::identity::{InputName, ObsIdentified, ObsUuid, SceneName};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AudioSourceScope {
    Global,
    #[default]
    ActiveScene,
    NestedScene,
    Group,
}

#[derive(Debug, Clone)]
pub(crate) struct AudioInput {
    /// The input's OBS name, which is also the name SceneDeck shows for it.
    pub(crate) id: InputName,
    /// Stable identity from the complete input inventory, when available.
    pub(crate) uuid: Option<ObsUuid>,
    pub(crate) source_scope: AudioSourceScope,
    pub(crate) parent_scene_path: Vec<SceneName>,
    pub(crate) muted: bool,
    /// The gain OBS reports as `inputVolumeMul`.
    pub(crate) volume_mul: LinearGain,
    /// The same gain as OBS reports it in `inputVolumeDb`.
    pub(crate) volume_db: Decibels,
}

impl AudioInput {
    pub(crate) fn new(
        id: InputName,
        muted: bool,
        volume_mul: LinearGain,
        volume_db: Decibels,
    ) -> Self {
        Self {
            uuid: None,
            id,
            source_scope: AudioSourceScope::ActiveScene,
            parent_scene_path: Vec::new(),
            muted,
            volume_mul,
            volume_db,
        }
    }

    pub(crate) fn with_source_context(
        mut self,
        source_scope: AudioSourceScope,
        parent_scene_path: Vec<SceneName>,
    ) -> Self {
        self.source_scope = source_scope;
        self.parent_scene_path = parent_scene_path;
        self
    }

    /// Record a gain OBS reported, which it always reports on both scales.
    pub(crate) fn set_volume(&mut self, volume_mul: LinearGain, volume_db: Decibels) {
        self.volume_mul = volume_mul;
        self.volume_db = volume_db;
    }

    pub(crate) fn with_identity(mut self, uuid: Option<ObsUuid>) -> Self {
        self.uuid = uuid;
        self
    }

    pub(crate) fn source_path_label(&self) -> Option<String> {
        if self.parent_scene_path.is_empty() {
            None
        } else {
            Some(self.parent_scene_path.join(" / "))
        }
    }
}

impl ObsIdentified for AudioInput {
    fn obs_name(&self) -> &str {
        &self.id
    }

    fn obs_uuid(&self) -> Option<&ObsUuid> {
        self.uuid.as_ref()
    }
}

//! Audio inputs as OBS reports them: identity, scope, mute and gain.

use crate::domain::kernel::identity::{InputName, ObsIdentified, SceneName};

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
    pub(crate) id: InputName,
    /// Stable identity from the complete input inventory, when available.
    pub(crate) uuid: Option<String>,
    pub(crate) name: String,
    pub(crate) display_name: String,
    pub(crate) source_scope: AudioSourceScope,
    pub(crate) parent_scene_path: Vec<SceneName>,
    pub(crate) muted: bool,
    /// Linear gain multiplier (1.0 = 0 dB, 0.0 = silence).
    pub(crate) volume_mul: f64,
    /// Gain in decibels.
    pub(crate) volume_db: f64,
}

impl AudioInput {
    pub(crate) fn new(id: InputName, muted: bool, volume_mul: f64, volume_db: f64) -> Self {
        Self {
            uuid: None,
            display_name: id.to_string(),
            name: id.to_string(),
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

    pub(crate) fn with_identity(mut self, uuid: Option<String>) -> Self {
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

    fn obs_uuid(&self) -> Option<&str> {
        self.uuid.as_deref()
    }
}

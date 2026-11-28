use i18n_embed_fl::fl;

use super::kernel::identity::{InputName, ObsIdentified, SceneName};
use crate::infra::i18n::LANGUAGE_LOADER;

pub mod gain;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum AudioSourceScope {
    Global,
    #[default]
    ActiveScene,
    NestedScene,
    Group,
}

impl AudioSourceScope {
    pub fn label(self) -> String {
        match self {
            Self::Global => fl!(LANGUAGE_LOADER, "audio-scope-global"),
            Self::ActiveScene => fl!(LANGUAGE_LOADER, "audio-scope-active"),
            Self::NestedScene => fl!(LANGUAGE_LOADER, "audio-scope-nested"),
            Self::Group => fl!(LANGUAGE_LOADER, "audio-scope-group"),
        }
    }

    pub const fn css_class(self) -> &'static str {
        match self {
            Self::Global => "audio-scope-global",
            Self::ActiveScene => "audio-scope-active",
            Self::NestedScene => "audio-scope-nested",
            Self::Group => "audio-scope-group",
        }
    }
}

#[derive(Debug, Clone)]
pub struct AudioInput {
    pub id: InputName,
    /// Stable identity from the complete input inventory, when available.
    pub uuid: Option<String>,
    pub name: String,
    pub display_name: String,
    pub source_scope: AudioSourceScope,
    pub parent_scene_path: Vec<SceneName>,
    pub muted: bool,
    /// Linear gain multiplier (1.0 = 0 dB, 0.0 = silence).
    pub volume_mul: f64,
    /// Gain in decibels.
    pub volume_db: f64,
}

impl AudioInput {
    pub fn new(id: InputName, muted: bool, volume_mul: f64, volume_db: f64) -> Self {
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

    pub fn with_source_context(
        mut self,
        source_scope: AudioSourceScope,
        parent_scene_path: Vec<SceneName>,
    ) -> Self {
        self.source_scope = source_scope;
        self.parent_scene_path = parent_scene_path;
        self
    }

    pub fn with_identity(mut self, uuid: Option<String>) -> Self {
        self.uuid = uuid;
        self
    }

    pub fn source_path_label(&self) -> Option<String> {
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

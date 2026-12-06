//! Serde form of one show workspace's curation.
//!
//! Show-workspace entries and YAML exports serialize [`SceneRegistry`] as it
//! is. `registry.json` adds a schema version around it (see `file`).

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::decks::SceneFilter;
use super::identity::RetainedScene;
use crate::domain::program::role::SceneRole;

/// Root curation payload.
///
/// `registry.json` stores this under `version` (see `RegistryFile`). The same
/// value is the in-memory curation `AppState` edits.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneRegistry {
    /// Per-scene metadata keyed by OBS scene name.
    #[serde(default)]
    pub scenes: HashMap<String, SceneEntry>,
    /// Last confirmed UUID for each named scene in this workspace.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub(crate) scene_uuids: HashMap<String, String>,
    /// Curation withheld after name reuse or an ambiguous rename.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) retained_scenes: Vec<RetainedScene>,
    /// User-defined display order for Inventory and Live scene cards.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scene_order: Vec<String>,
    /// Current view shared by Inventory and Live in this workspace.
    #[serde(default)]
    pub(crate) scene_filter: SceneFilter,
    /// Named views kept separately for every workspace.
    #[serde(
        default,
        deserialize_with = "super::decks::deserialize_decks",
        skip_serializing_if = "std::collections::BTreeMap::is_empty"
    )]
    pub(crate) decks: std::collections::BTreeMap<String, SceneFilter>,
    /// Explicit actions keep their bindings when scene cards are reordered.
    ///
    /// The JSON array is the stored DTO. [`ActionBindings`](crate::domain::workspace::action_shortcut::ActionBindings)
    /// loads every saved shortcut, including one its constructor would refuse,
    /// and leaves that shortcut inactive until the operator replaces it.
    #[serde(
        default,
        skip_serializing_if = "crate::domain::workspace::action_shortcut::ActionBindings::is_empty"
    )]
    pub(crate) action_bindings: crate::domain::workspace::action_shortcut::ActionBindings,
    /// Ordered Live controls, independent of scene order and keyboard bindings.
    ///
    /// The JSON array is the stored list.
    /// [`QuickActionPins`](crate::domain::workspace::operator_action::QuickActionPins)
    /// decides order and which pins are enabled. A saved pin still loads as
    /// it was written.
    #[serde(
        default,
        skip_serializing_if = "crate::domain::workspace::operator_action::QuickActionPins::is_empty"
    )]
    pub(crate) quick_actions: crate::domain::workspace::operator_action::QuickActionPins,
    /// Audio expectations are opt-in and scoped to this production's inputs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) audio_alerts: Vec<crate::domain::diagnostics::health::audio_rule::AudioRule>,
    /// Named gain/mute snapshots belonging only to this connection/collection.
    ///
    /// [`PresetLibrary`](crate::domain::audio::preset::PresetLibrary) admits
    /// the name and the cap on load and on every edit, and the JSON object
    /// stays a map of name to preset.
    #[serde(
        default,
        skip_serializing_if = "crate::domain::audio::preset::PresetLibrary::is_empty"
    )]
    pub(crate) audio_presets: crate::domain::audio::preset::PresetLibrary,
    /// Per-audio-input metadata keyed by OBS input name.
    ///
    /// Audio inputs have no roles or ordering, only presentation, so they get
    /// their own map rather than being squeezed into `scenes`.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub inputs: HashMap<String, InputEntry>,
    /// Graph validation rules stored as role keys for human-editable files.
    #[serde(default)]
    pub rules: RuleConfig,
}

/// Serde name of [`SceneRegistry`] at the domain boundary.
///
/// The struct name stays so existing edits and the file writer keep their type.
pub type SceneRegistryDto = SceneRegistry;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SceneRenameResult {
    Unchanged,
    Renamed,
    Conflict,
}

/// Serialized metadata for one OBS scene.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneEntry {
    /// Local classification used by Live, Graph, and Doctor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<SceneRole>,
    /// Free-form labels used to organize and find scenes.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Whether the operator has marked this scene as a favorite.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub favorite: bool,
    /// Protected scenes are expected to be building blocks, not live switches.
    #[serde(default)]
    pub protected: bool,
    /// Optional scene-card accent stored as an opaque RGB hex value. Alpha is
    /// intentionally not persisted; Live always renders it at 50%.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent_color: Option<String>,
    /// Optional icon key from `domain::curation::icon`. Unknown keys are ignored when
    /// rendering, so a registry from a newer build stays readable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

/// Serialized metadata for one OBS audio input.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputEntry {
    /// Optional icon key from `domain::curation::icon`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

/// Graph dependency rules evaluated by the Doctor.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleConfig {
    /// Role keys that Primary scenes may depend on without warning.
    #[serde(default)]
    pub primary_can_depend_on: Vec<String>,
    /// Role keys that Module scenes may depend on without warning.
    #[serde(default)]
    pub module_can_depend_on: Vec<String>,
    /// Pairs `[from_role, to_role]` that are unconditionally forbidden.
    #[serde(default)]
    pub forbidden_edges: Vec<[String; 2]>,
}

impl SceneEntry {
    /// Whether the entry carries no metadata worth keeping.
    ///
    /// This is the only place the rule is written down. Two call sites used to
    /// re-derive it and both forgot `icon`, which silently dropped a scene's
    /// icon whenever its role or accent was cleared.
    pub(crate) fn is_empty(&self) -> bool {
        self.role.is_none()
            && self.tags.is_empty()
            && !self.favorite
            && !self.protected
            && self.accent_color.is_none()
            && self.icon.is_none()
    }
}

use crate::domain::kernel::identity::{InputName, SceneName};
use crate::domain::kernel::string_enum::string_enum_serde;
use crate::domain::revision::Generation;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::enum_variant_names)]
pub(crate) enum MixerMode {
    #[default]
    ActiveScene,
    SelectedScene,
    PinnedScene,
}

impl MixerMode {
    /// Every mode, in the order the Mixer page lists them.
    pub(crate) const ALL: [Self; 3] = [Self::ActiveScene, Self::SelectedScene, Self::PinnedScene];

    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::ActiveScene => "active",
            Self::SelectedScene => "selected",
            Self::PinnedScene => "pinned",
        }
    }
}

impl std::str::FromStr for MixerMode {
    type Err = std::convert::Infallible;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Ok(match value {
            "selected" => Self::SelectedScene,
            "pinned" => Self::PinnedScene,
            _ => Self::ActiveScene,
        })
    }
}

string_enum_serde!(MixerMode);

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MixerGrouping {
    #[default]
    Scope,
    ScenePath,
    None,
}

impl MixerGrouping {
    /// Every grouping, in the order the Mixer page lists them.
    pub(crate) const ALL: [Self; 3] = [Self::Scope, Self::ScenePath, Self::None];

    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Scope => "scope",
            Self::ScenePath => "scene_path",
            Self::None => "none",
        }
    }
}

impl std::str::FromStr for MixerGrouping {
    type Err = std::convert::Infallible;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Ok(match value {
            "scene_path" => Self::ScenePath,
            "none" => Self::None,
            _ => Self::Scope,
        })
    }
}

string_enum_serde!(MixerGrouping);

/// Which scene the Mixer page shows and how it groups inputs, kept in config.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct MixerPreference {
    #[serde(default)]
    pub(crate) mode: MixerMode,
    #[serde(default)]
    pub(crate) selected_scene: Option<SceneName>,
    #[serde(default)]
    pub(crate) pinned_scene: Option<SceneName>,
    #[serde(default)]
    pub(crate) grouping: MixerGrouping,
}

/// Mixer page state that lasts one app session and is never saved.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct MixerSession {
    pub(crate) search: String,
    /// Inputs whose faders are locked against local edits. A lock is a
    /// safeguard against accidental drags during a show, not a preference to
    /// carry into the next one.
    pub(crate) locked_inputs: BTreeSet<InputName>,
}

/// Issued on the state-owning thread before dispatch, then echoed unchanged by
/// the controller. Scene names cannot identify retries or session/collection ABA.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MixerAudioRequest {
    pub(crate) id: Generation,
    pub(crate) scope_epoch: Generation,
    pub(crate) scene: SceneName,
}

impl MixerAudioRequest {
    pub(crate) fn scene(&self) -> &SceneName {
        &self.scene
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixer_mode_uses_stable_config_values() {
        assert_eq!(
            serde_json::to_string(&MixerMode::PinnedScene).unwrap(),
            "\"pinned\""
        );
        let mode: MixerMode = serde_json::from_str("\"future\"").unwrap();
        assert_eq!(mode, MixerMode::ActiveScene);
    }

    #[test]
    fn mixer_preference_serializes_only_its_saved_fields() {
        let preference = MixerPreference {
            mode: MixerMode::PinnedScene,
            selected_scene: Some("Main".into()),
            pinned_scene: Some("Main".into()),
            grouping: MixerGrouping::ScenePath,
        };

        let json = serde_json::to_string(&preference).unwrap();
        assert_eq!(
            json,
            r#"{"mode":"pinned","selected_scene":"Main","pinned_scene":"Main","grouping":"scene_path"}"#
        );
        assert_eq!(
            serde_json::from_str::<MixerPreference>(r#"{"search":"mic","locked_inputs":["Mic"]}"#)
                .unwrap(),
            MixerPreference::default()
        );
    }
}

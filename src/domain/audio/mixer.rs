use crate::domain::kernel::identity::{InputName, SceneName};
use crate::domain::kernel::string_enum::string_enum;
use crate::domain::revision::Generation;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

string_enum! {
    /// Which scene the Mixer page follows. Declared in the order the Mixer
    /// page lists the modes.
    #[allow(clippy::enum_variant_names)]
    pub(crate) enum MixerMode default ActiveScene {
        ActiveScene => "active",
        SelectedScene => "selected",
        PinnedScene => "pinned",
    }
}

string_enum! {
    /// How the Mixer page groups inputs. Declared in the order the Mixer page
    /// lists the groupings.
    pub(crate) enum MixerGrouping default Scope {
        Scope => "scope",
        ScenePath => "scene_path",
        None => "none",
    }
}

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

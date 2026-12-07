use crate::domain::kernel::identity::SceneName;
use crate::domain::kernel::string_enum::string_enum;
use crate::domain::revision::Generation;
use serde::{Deserialize, Serialize};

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

/// Why [`MixerPreference::refresh_target`] chose its scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MixerSceneRefreshTargetReason {
    DirectSelectedScene,
    DirectPinnedScene,
    SelectedModeCurrentSceneFallback,
    PinnedModeSelectedSceneFallback,
    PinnedModeCurrentSceneFallback,
}

/// Scene a Mixer refresh should read, and the rule that produced it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MixerSceneRefreshTarget<'a> {
    pub(crate) scene: &'a str,
    pub(crate) reason: MixerSceneRefreshTargetReason,
}

impl MixerPreference {
    /// Scene a selected or pinned Mixer refresh reads, and why that scene.
    ///
    /// Active mode renders the live active-scene audio and must not dispatch
    /// a scene-specific refresh, so it has no target. Selected mode uses the
    /// selected scene, then the current scene. Pinned mode uses the pinned
    /// scene, then the selected scene, then the current scene.
    pub(crate) fn refresh_target<'a>(
        &'a self,
        current: Option<&'a SceneName>,
    ) -> Option<MixerSceneRefreshTarget<'a>> {
        let current = current.map(SceneName::as_str);
        match self.mode {
            MixerMode::ActiveScene => None,
            MixerMode::SelectedScene => scene_target(
                self.selected_scene.as_deref(),
                MixerSceneRefreshTargetReason::DirectSelectedScene,
            )
            .or(scene_target(
                current,
                MixerSceneRefreshTargetReason::SelectedModeCurrentSceneFallback,
            )),
            MixerMode::PinnedScene => scene_target(
                self.pinned_scene.as_deref(),
                MixerSceneRefreshTargetReason::DirectPinnedScene,
            )
            .or(scene_target(
                self.selected_scene.as_deref(),
                MixerSceneRefreshTargetReason::PinnedModeSelectedSceneFallback,
            ))
            .or(scene_target(
                current,
                MixerSceneRefreshTargetReason::PinnedModeCurrentSceneFallback,
            )),
        }
    }

    /// Record the scene the operator picked. Pinned mode also moves the pin.
    ///
    /// Clearing the selection leaves the previous pin in place.
    pub(crate) fn select_scene(&mut self, scene: Option<SceneName>) {
        if self.mode == MixerMode::PinnedScene && scene.is_some() {
            self.pinned_scene = scene.clone();
        }
        self.selected_scene = scene;
    }
}

fn scene_target(
    scene: Option<&str>,
    reason: MixerSceneRefreshTargetReason,
) -> Option<MixerSceneRefreshTarget<'_>> {
    scene.map(|scene| MixerSceneRefreshTarget { scene, reason })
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

    #[test]
    fn select_scene_moves_the_pin_only_while_pinned_and_a_scene_is_chosen() {
        let mut preference = MixerPreference {
            mode: MixerMode::PinnedScene,
            selected_scene: Some("Old".into()),
            pinned_scene: Some("Pinned".into()),
            grouping: MixerGrouping::None,
        };
        preference.select_scene(Some("Guest".into()));
        assert_eq!(preference.selected_scene.as_deref(), Some("Guest"));
        assert_eq!(preference.pinned_scene.as_deref(), Some("Guest"));
        preference.select_scene(None);
        assert_eq!(preference.selected_scene, None);
        assert_eq!(preference.pinned_scene.as_deref(), Some("Guest"));
        preference.mode = MixerMode::SelectedScene;
        preference.select_scene(Some("Main".into()));
        assert_eq!(preference.selected_scene.as_deref(), Some("Main"));
        assert_eq!(preference.pinned_scene.as_deref(), Some("Guest"));
    }

    /// The scenes a mixer target can come from.
    struct SceneChoice {
        mode: MixerMode,
        current: Option<&'static str>,
        selected: Option<&'static str>,
        pinned: Option<&'static str>,
    }

    /// `label` is the name the case had as its own test, so a failure still
    /// points at it.
    struct RefreshTargetCase {
        label: &'static str,
        scenes: SceneChoice,
        expected: Option<MixerSceneRefreshTarget<'static>>,
    }

    const REFRESH_TARGETS: [RefreshTargetCase; 8] = [
        RefreshTargetCase {
            label: "mixer_scene_refresh_target_active_mode_has_no_scene_specific_target",
            scenes: SceneChoice {
                mode: MixerMode::ActiveScene,
                current: Some("Active"),
                selected: Some("Selected"),
                pinned: Some("Pinned"),
            },
            expected: None,
        },
        RefreshTargetCase {
            label: "mixer_scene_refresh_target_selected_mode_uses_selected_scene",
            scenes: SceneChoice {
                mode: MixerMode::SelectedScene,
                current: Some("Active"),
                selected: Some("Selected"),
                pinned: None,
            },
            expected: Some(MixerSceneRefreshTarget {
                scene: "Selected",
                reason: MixerSceneRefreshTargetReason::DirectSelectedScene,
            }),
        },
        RefreshTargetCase {
            label: "mixer_scene_refresh_target_selected_mode_falls_back_to_current_scene",
            scenes: SceneChoice {
                mode: MixerMode::SelectedScene,
                current: Some("Active"),
                selected: None,
                pinned: None,
            },
            expected: Some(MixerSceneRefreshTarget {
                scene: "Active",
                reason: MixerSceneRefreshTargetReason::SelectedModeCurrentSceneFallback,
            }),
        },
        RefreshTargetCase {
            label: "mixer_scene_refresh_target_selected_mode_reports_none_without_selected_or_current_scene",
            scenes: SceneChoice {
                mode: MixerMode::SelectedScene,
                current: None,
                selected: None,
                pinned: None,
            },
            expected: None,
        },
        RefreshTargetCase {
            label: "mixer_scene_refresh_target_pinned_mode_uses_pinned_scene",
            scenes: SceneChoice {
                mode: MixerMode::PinnedScene,
                current: Some("Active"),
                selected: Some("Selected"),
                pinned: Some("Pinned"),
            },
            expected: Some(MixerSceneRefreshTarget {
                scene: "Pinned",
                reason: MixerSceneRefreshTargetReason::DirectPinnedScene,
            }),
        },
        RefreshTargetCase {
            label: "mixer_scene_refresh_target_pinned_mode_falls_back_to_selected_scene",
            scenes: SceneChoice {
                mode: MixerMode::PinnedScene,
                current: Some("Active"),
                selected: Some("Selected"),
                pinned: None,
            },
            expected: Some(MixerSceneRefreshTarget {
                scene: "Selected",
                reason: MixerSceneRefreshTargetReason::PinnedModeSelectedSceneFallback,
            }),
        },
        RefreshTargetCase {
            label: "mixer_scene_refresh_target_pinned_mode_falls_back_to_current_scene",
            scenes: SceneChoice {
                mode: MixerMode::PinnedScene,
                current: Some("Active"),
                selected: None,
                pinned: None,
            },
            expected: Some(MixerSceneRefreshTarget {
                scene: "Active",
                reason: MixerSceneRefreshTargetReason::PinnedModeCurrentSceneFallback,
            }),
        },
        RefreshTargetCase {
            label: "mixer_scene_refresh_target_pinned_mode_reports_none_without_any_fallback_scene",
            scenes: SceneChoice {
                mode: MixerMode::PinnedScene,
                current: None,
                selected: None,
                pinned: None,
            },
            expected: None,
        },
    ];

    #[test]
    fn mixer_scene_refresh_target_follows_the_mode_and_its_fallbacks() {
        for case in REFRESH_TARGETS {
            let label = case.label;
            let preference = MixerPreference {
                mode: case.scenes.mode,
                selected_scene: case.scenes.selected.map(SceneName::from),
                pinned_scene: case.scenes.pinned.map(SceneName::from),
                grouping: MixerGrouping::default(),
            };
            let current = case.scenes.current.map(SceneName::from);
            let target = preference.refresh_target(current.as_ref());

            assert_eq!(target, case.expected, "{label}");
            assert_eq!(
                target.map(|target| target.scene),
                case.expected.map(|target| target.scene),
                "{label}"
            );
        }
    }
}

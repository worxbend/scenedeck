use std::collections::HashMap;

use super::*;
use crate::domain::kernel::identity::ObsUuid;
use crate::domain::program::studio::{StudioMode, StudioState};
use crate::domain::test_support::audio::observed_input;
use crate::domain::test_support::workspace::scene_item_id;
use crate::domain::workspace::source::{MediaStatus, SourceFilter, SourceItem};

const CAMERA: &str = "Camera <b>One</b>";

/// What one connected, curated show reports: a live scene in Studio Mode and
/// an unmuted microphone with a disabled limiter.
struct Show {
    scenes: Vec<Scene>,
    snapshot: ControlSnapshot,
    inputs: Vec<InputIdentity>,
    audio: Vec<AudioInput>,
    observations: Vec<InputObservation>,
}

impl Show {
    fn new() -> Self {
        Self {
            scenes: vec![Scene {
                id: CAMERA.into(),
                uuid: ObsUuid::parse("scene-1"),
            }],
            snapshot: ControlSnapshot {
                studio: StudioState {
                    mode: StudioMode::On { preview: None },
                    ..Default::default()
                },
                replay_active: Some(true),
                items: vec![SourceItem {
                    owner: CAMERA.into(),
                    item_id: scene_item_id(1),
                    input: "Microphone".into(),
                    input_uuid: ObsUuid::parse("input-1"),
                    kind: None,
                    path: vec![],
                    enabled: true,
                    ancestor_enabled: true,
                    is_group: false,
                    is_scene: false,
                }],
                ..Default::default()
            },
            inputs: vec![InputIdentity {
                target: microphone(),
                kind: "audio".into(),
            }],
            audio: vec![observed_input("Microphone", false, 1.0, 0.0)
                .with_identity(ObsUuid::parse("input-1"))],
            observations: vec![InputObservation {
                target: microphone(),
                media: None,
                filters: Some(Ok(vec![limiter(false)])),
            }],
        }
    }

    fn context(&self) -> ResolutionContext<'_> {
        ResolutionContext {
            readiness: Readiness::Ready,
            observation_current: true,
            studio_mode: self.snapshot.studio.mode.enabled(),
            capabilities: [
                ObsCapability::SetCurrentPreviewScene,
                ObsCapability::SetCurrentProgramScene,
                ObsCapability::SetInputMute,
                ObsCapability::SaveReplayBuffer,
                ObsCapability::SetSourceFilterEnabled,
            ]
            .into_iter()
            .collect(),
            scenes: &self.scenes,
            scene_roles: HashMap::from([(CAMERA, SceneRole::Primary)]),
            snapshot: Some(&self.snapshot),
            inputs: &self.inputs,
            audio: &self.audio,
            observations: &self.observations,
        }
    }
}

fn microphone() -> ActionTarget {
    ActionTarget {
        name: "Microphone".into(),
        uuid: ObsUuid::parse("input-1"),
    }
}

fn limiter(enabled: bool) -> SourceFilter {
    SourceFilter {
        name: "Limiter".into(),
        kind: "limiter_filter".into(),
        enabled,
    }
}

fn scene() -> OperatorAction {
    OperatorAction::Scene {
        target: ActionTarget {
            name: CAMERA.into(),
            uuid: ObsUuid::parse("scene-1"),
        },
    }
}

fn activate(scene: &str, studio_enabled: bool) -> Option<ResolvedAction> {
    Some(ResolvedAction::Control(ControlAction::Program(
        ProgramCommand::ActivateScene {
            scene: scene.into(),
            studio_enabled,
        },
    )))
}

fn mute(input: &str, muted: bool) -> Option<ResolvedAction> {
    Some(ResolvedAction::Control(ControlAction::Audio(
        AudioCommand::Mute {
            input: input.into(),
            muted,
        },
    )))
}

fn set_filter(enabled: bool) -> Option<ResolvedAction> {
    Some(ResolvedAction::Control(set_filter_enabled(
        "Microphone".into(),
        &"Limiter".into(),
        enabled,
    )))
}

#[test]
fn scene_resolution_retains_identity_and_requires_role_freshness_and_capability() {
    let show = Show::new();
    assert_eq!(scene().resolve(&show.context()), activate(CAMERA, true));
    let program = ResolutionContext {
        studio_mode: Some(false),
        ..show.context()
    };
    assert_eq!(scene().resolve(&program), activate(CAMERA, false));
    let trusted_scene_control = ResolutionContext {
        observation_current: false,
        ..show.context()
    };
    assert_eq!(
        scene().resolve(&trusted_scene_control),
        activate(CAMERA, true)
    );

    let mut renamed = Show::new();
    renamed.scenes[0].id = "Renamed".into();
    let context = ResolutionContext {
        scene_roles: HashMap::from([("Renamed", SceneRole::Primary)]),
        ..renamed.context()
    };
    assert_eq!(scene().resolve(&context), activate("Renamed", true));

    let mut replaced = Show::new();
    replaced.scenes[0].uuid = ObsUuid::parse("replacement");
    assert_eq!(scene().resolve(&replaced.context()), None);
    let mut duplicated = Show::new();
    duplicated.scenes.push(duplicated.scenes[0].clone());
    assert_eq!(scene().resolve(&duplicated.context()), None);

    let show = Show::new();
    for unready in [
        ResolutionContext {
            studio_mode: None,
            ..show.context()
        },
        ResolutionContext {
            capabilities: ObsCapabilities::default(),
            ..show.context()
        },
        ResolutionContext {
            scene_roles: HashMap::from([(CAMERA, SceneRole::Module)]),
            ..show.context()
        },
        ResolutionContext {
            readiness: Readiness::CollectionReady,
            ..show.context()
        },
        ResolutionContext {
            readiness: Readiness::Loading,
            ..show.context()
        },
    ] {
        assert_eq!(scene().resolve(&unready), None);
    }
}

#[test]
fn source_intents_never_invert_or_target_a_replacement() {
    let mut show = Show::new();
    let muted = OperatorAction::SetMuted {
        target: microphone(),
        muted: true,
    };
    assert_eq!(muted.resolve(&show.context()), mute("Microphone", true));
    show.audio[0].muted = true;
    assert_eq!(muted.resolve(&show.context()), mute("Microphone", true));
    let enabled = OperatorAction::SetFilterEnabled {
        target: microphone(),
        filter: "Limiter".into(),
        enabled: true,
    };
    assert_eq!(enabled.resolve(&show.context()), set_filter(true));
    show.observations[0].filters = Some(Ok(vec![limiter(true)]));
    assert_eq!(enabled.resolve(&show.context()), set_filter(true));

    let open = OperatorAction::OpenSource {
        target: microphone(),
    };
    assert_eq!(
        open.resolve(&show.context()),
        Some(ResolvedAction::OpenSource("Microphone".into()))
    );
    let duplicate = show.snapshot.items[0].clone();
    show.snapshot.items.push(duplicate);
    assert!(
        open.resolve(&show.context()).is_some(),
        "repeated uses of one input are one target"
    );
    let mut conflicting = show.inputs[0].clone();
    conflicting.target.uuid = ObsUuid::parse("different");
    show.inputs.push(conflicting);
    assert!(
        open.resolve(&show.context()).is_none(),
        "ambiguous names cannot be dispatched by name"
    );

    let mut replaced = Show::new();
    replaced.inputs[0].target.uuid = ObsUuid::parse("replacement");
    assert!(open.resolve(&replaced.context()).is_none());
}

#[test]
fn audio_actions_keep_identity_across_renames() {
    let mut show = Show::new();
    show.snapshot.items.clear();
    let action = OperatorAction::SetMuted {
        target: microphone(),
        muted: true,
    };
    show.audio[0].id = "Renamed".into();
    show.inputs[0].target.name = "Renamed".into();
    assert_eq!(action.resolve(&show.context()), mute("Renamed", true));
    show.audio[0].uuid = ObsUuid::parse("replacement");
    assert_eq!(action.resolve(&show.context()), None);
    show.audio[0].uuid = ObsUuid::parse("input-1");
    let stale = ResolutionContext {
        observation_current: false,
        ..show.context()
    };
    assert_eq!(action.resolve(&stale), None);
}

#[test]
fn replay_and_source_controls_do_not_wait_for_the_show_curation() {
    let show = Show::new();
    let curation_loading = ResolutionContext {
        readiness: Readiness::CollectionReady,
        ..show.context()
    };
    assert!(OperatorAction::SaveReplay
        .resolve(&curation_loading)
        .is_some());
    assert_eq!(OperatorAction::SaveReplay.observe(&curation_loading), None);
}

#[test]
fn replay_and_source_controls_require_current_observations() {
    let show = Show::new();
    assert_eq!(
        OperatorAction::SaveReplay.resolve(&show.context()),
        Some(ResolvedAction::Control(ControlAction::Output(
            OutputCommand::SaveReplay
        )))
    );
    let mut inactive = Show::new();
    inactive.snapshot.replay_active = Some(false);
    assert_eq!(
        OperatorAction::SaveReplay.resolve(&inactive.context()),
        None
    );
    for unready in [
        ResolutionContext {
            observation_current: false,
            ..show.context()
        },
        ResolutionContext {
            capabilities: ObsCapabilities::default(),
            ..show.context()
        },
        ResolutionContext {
            readiness: Readiness::Loading,
            ..show.context()
        },
        ResolutionContext {
            snapshot: None,
            ..show.context()
        },
    ] {
        assert_eq!(OperatorAction::SaveReplay.resolve(&unready), None);
    }

    let target = ActionTarget {
        name: "Old".into(),
        uuid: ObsUuid::parse("id"),
    };
    assert!(target.matches("Renamed", Some("id")));
    assert!(!target.matches("Old", None));
    assert!(!ActionTarget {
        name: "Old".into(),
        uuid: None
    }
    .matches("Old", Some("new")));
}

#[test]
fn media_and_filters_use_targeted_reads_without_sources_selection() {
    let mut show = Show::new();
    show.snapshot.items.clear();
    show.observations[0].media = Some(Ok(MediaStatus {
        state: MediaState::Playing,
        duration_ms: Some(5000),
        cursor_ms: Some(0),
    }));
    let restart = OperatorAction::RestartMedia {
        target: microphone(),
    };
    let enabled = OperatorAction::SetFilterEnabled {
        target: microphone(),
        filter: "Limiter".into(),
        enabled: true,
    };
    let with_media = |show: &Show| {
        let mut context = show.context();
        context
            .capabilities
            .extend([ObsCapability::TriggerMediaInputAction]);
        restart.resolve(&context)
    };
    assert_eq!(restart.resolve(&show.context()), None);
    assert_eq!(
        with_media(&show),
        Some(ResolvedAction::Control(ControlAction::Source(
            SourceCommand::Media {
                input: "Microphone".into(),
                action: MediaAction::Restart,
            }
        )))
    );
    assert_eq!(enabled.resolve(&show.context()), set_filter(true));

    show.observations[0].filters = Some(Err("unavailable".into()));
    assert_eq!(enabled.resolve(&show.context()), None);
    assert!(with_media(&show).is_some());
    show.inputs.clear();
    assert!(
        with_media(&show).is_none(),
        "old targeted data cannot authorize a write without inventory"
    );
}

#[test]
fn observations_report_state_instead_of_requested_values() {
    let mut show = Show::new();
    let muted = OperatorAction::SetMuted {
        target: microphone(),
        muted: true,
    };
    let enabled = OperatorAction::SetFilterEnabled {
        target: microphone(),
        filter: "Limiter".into(),
        enabled: true,
    };
    let observe = |action: &OperatorAction, show: &Show| action.observe(&show.context());
    assert_eq!(observe(&muted, &show), Some(ObservedActionState::Unmuted));
    assert_eq!(
        observe(&enabled, &show),
        Some(ObservedActionState::FilterDisabled)
    );
    show.audio[0].muted = true;
    assert_eq!(observe(&muted, &show), Some(ObservedActionState::Muted));
    let open = OperatorAction::OpenSource {
        target: microphone(),
    };
    assert_eq!(observe(&open, &show), Some(ObservedActionState::Ready));
    show.observations[0].media = Some(Ok(MediaStatus {
        state: MediaState::Paused,
        duration_ms: None,
        cursor_ms: None,
    }));
    let restart = OperatorAction::RestartMedia {
        target: microphone(),
    };
    assert_eq!(
        observe(&restart, &show),
        Some(ObservedActionState::Media(MediaState::Paused))
    );

    show.snapshot.replay_active = Some(false);
    assert_eq!(
        observe(&OperatorAction::SaveReplay, &show),
        Some(ObservedActionState::ReplayInactive)
    );
    assert_eq!(observe(&scene(), &show), Some(ObservedActionState::Ready));
    show.snapshot.studio.mode = StudioMode::On {
        preview: Some(CAMERA.into()),
    };
    assert_eq!(
        observe(&scene(), &show),
        Some(ObservedActionState::OnPreview)
    );
    show.snapshot.studio.program = Some(CAMERA.into());
    assert_eq!(
        observe(&scene(), &show),
        Some(ObservedActionState::OnProgram)
    );

    let show = Show::new();
    for unready in [
        ResolutionContext {
            observation_current: false,
            ..show.context()
        },
        ResolutionContext {
            readiness: Readiness::Loading,
            ..show.context()
        },
        ResolutionContext {
            readiness: Readiness::CollectionReady,
            ..show.context()
        },
        ResolutionContext {
            inputs: &[],
            ..show.context()
        },
    ] {
        assert_eq!(muted.observe(&unready), None);
    }
    let mut replaced = Show::new();
    replaced.inputs[0].target.uuid = ObsUuid::parse("replacement");
    assert_eq!(observe(&muted, &replaced), None);
}

#[test]
fn toggles_resolve_to_explicit_values_only_from_current_observations() {
    let mut show = Show::new();
    let toggle_mute = OperatorAction::ToggleMuted {
        target: microphone(),
    };
    let toggle_filter = OperatorAction::ToggleFilter {
        target: microphone(),
        filter: "Limiter".into(),
    };
    for value in [false, true] {
        show.audio[0].muted = value;
        show.observations[0].filters = Some(Ok(vec![limiter(value)]));
        assert_eq!(
            toggle_mute.resolve(&show.context()),
            mute("Microphone", !value)
        );
        assert_eq!(toggle_filter.resolve(&show.context()), set_filter(!value));
    }
    show.observations[0].filters = Some(Err("unavailable".into()));
    assert_eq!(toggle_filter.resolve(&show.context()), None);
    let stale = ResolutionContext {
        observation_current: false,
        ..show.context()
    };
    assert_eq!(toggle_mute.resolve(&stale), None);
}

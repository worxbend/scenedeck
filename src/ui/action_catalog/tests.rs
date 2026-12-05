use super::*;
use crate::controller::state::RegistryStatus;
use crate::domain::connection::capabilities::ObsCapability;
use crate::domain::connection::status::ObsStatus;
use crate::domain::test_support::workspace::scene_item_id;
use crate::domain::{
    kernel::identity::ObsUuid,
    program::{
        role::SceneRole,
        scene::Scene,
        studio::{StudioMode, StudioState},
    },
    workspace::source::{ControlSnapshot, SourceDetail, SourceFilter, SourceItem},
};
use crate::infra::i18n::LANGUAGE_LOADER;
use crate::storage::registry::SceneEntry;
use std::time::Instant;

pub(crate) fn connected() -> AppState {
    let mut state = crate::controller::test_support::state::app_state();
    state.obs_status = ObsStatus::Connected {
        obs_version: "fixture".into(),
    };
    state.scope.set_collection(Some("Show"));
    state.scene_inventory.scenes.push(Scene {
        id: "Camera <b>One</b>".into(),
        uuid: ObsUuid::parse("scene-1"),
    });
    state.registry.scenes.insert(
        "Camera <b>One</b>".into(),
        SceneEntry {
            role: Some(SceneRole::Primary),
            tags: vec!["Interview".into()],
            ..Default::default()
        },
    );
    state.show_registry.status = RegistryStatus::Ready;
    state.workspace.snapshot = Some(ControlSnapshot {
        studio: StudioState {
            mode: StudioMode::On { preview: None },
            ..Default::default()
        },
        replay_active: Some(true),
        items: vec![SourceItem {
            owner: "Camera <b>One</b>".into(),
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
    });
    state.workspace.observed_at = Some(Instant::now());
    state.workspace.detail = Some(SourceDetail {
        input: "Microphone".into(),
        muted: Some(false),
        filters: vec![SourceFilter {
            name: "Limiter".into(),
            kind: "limiter_filter".into(),
            enabled: false,
        }],
        ..Default::default()
    });
    state.workspace.input_catalog = Some(Ok(vec![
        crate::domain::workspace::operator_input::InputIdentity {
            target: ActionTarget {
                name: "Microphone".into(),
                uuid: ObsUuid::parse("input-1"),
            },
            kind: "audio".into(),
        },
    ]));
    state.workspace.audio =
        vec![
            crate::domain::test_support::audio::observed_input("Microphone", false, 1.0, 0.0)
                .with_identity(ObsUuid::parse("input-1")),
        ];
    state.workspace.operator_inputs =
        vec![crate::domain::workspace::operator_input::InputObservation {
            target: ActionTarget {
                name: "Microphone".into(),
                uuid: ObsUuid::parse("input-1"),
            },
            media: None,
            filters: Some(Ok(state.workspace.detail.as_ref().unwrap().filters.clone())),
        }];
    state.capabilities = [
        ObsCapability::SetCurrentPreviewScene,
        ObsCapability::SetCurrentProgramScene,
        ObsCapability::SetInputMute,
        ObsCapability::SaveReplayBuffer,
        ObsCapability::SetSourceFilterEnabled,
    ]
    .into_iter()
    .collect();
    state
}

fn scene() -> OperatorAction {
    OperatorAction::Scene {
        target: ActionTarget {
            name: "Camera <b>One</b>".into(),
            uuid: ObsUuid::parse("scene-1"),
        },
    }
}

#[test]
fn search_includes_tags_and_hidden_scenes_and_navigation_works_offline() {
    let mut state = connected();
    state.registry.scene_filter.query = "no match".into();
    let filtered: Vec<_> = entries(&state, Instant::now())
        .into_iter()
        .filter(|e| e.matches("INTERVIEW camera"))
        .collect();
    assert_eq!(filtered.len(), 1);
    assert!(filtered[0].available);
    assert!(filtered[0].label.contains("<b>One</b>"));
    assert!(!filtered[0].matches("interview missing"));
    state.obs_status = ObsStatus::Disconnected;
    for entry in entries(&state, Instant::now()) {
        assert_eq!(
            entry.available,
            matches!(
                entry.action,
                CatalogAction::Page(_) | CatalogAction::Bookmarks | CatalogAction::Reports
            )
        );
    }
}

#[test]
fn entries_offer_the_controls_observed_inputs_support_on_any_page() {
    use crate::domain::workspace::source::{MediaState, MediaStatus};
    let mut state = connected();
    state.current_page = Page::Mixer;
    state.workspace.selected_input = Some("Unrelated editor".into());
    state.workspace.detail = None;
    state.workspace.snapshot.as_mut().unwrap().items.clear();
    state
        .capabilities
        .extend([ObsCapability::TriggerMediaInputAction]);
    let target = state.workspace.operator_inputs[0].target.clone();
    state.workspace.operator_inputs[0].media = Some(Ok(MediaStatus {
        state: MediaState::Playing,
        duration_ms: Some(5000),
        cursor_ms: Some(0),
    }));
    for action in [
        OperatorAction::SetMuted {
            target: target.clone(),
            muted: true,
        },
        OperatorAction::RestartMedia {
            target: target.clone(),
        },
        OperatorAction::SetFilterEnabled {
            target,
            filter: "Limiter".into(),
            enabled: true,
        },
    ] {
        assert!(
            entries(&state, Instant::now())
                .iter()
                .any(
                    |entry| entry.action == CatalogAction::Operator(action.clone())
                        && entry.available
                ),
            "{action:?}"
        );
    }
    state.workspace.invalidate(0);
    assert!(state.workspace.operator_inputs.is_empty());
    assert!(state.workspace.input_catalog.is_none());
}

#[test]
fn binding_entries_add_toggles_and_the_opposite_explicit_values() {
    let state = connected();
    let target = state.workspace.operator_inputs[0].target.clone();
    let choices = binding_entries(&state, Instant::now());
    for action in [
        OperatorAction::ToggleMuted {
            target: target.clone(),
        },
        OperatorAction::SetMuted {
            target: target.clone(),
            muted: false,
        },
        OperatorAction::ToggleFilter {
            target: target.clone(),
            filter: "Limiter".into(),
        },
        OperatorAction::SetFilterEnabled {
            target,
            filter: "Limiter".into(),
            enabled: false,
        },
    ] {
        assert!(
            choices.iter().any(
                |entry| entry.action == CatalogAction::Operator(action.clone()) && entry.available
            ),
            "{action:?}"
        );
    }
}

#[test]
fn pins_render_the_observed_state_of_the_current_app_state() {
    let mut state = connected();
    let mute = OperatorAction::SetMuted {
        target: state.workspace.operator_inputs[0].target.clone(),
        muted: true,
    };
    assert_eq!(
        observed_label(&state, &mute, Instant::now()),
        Some(fl!(LANGUAGE_LOADER, "quick-unmuted"))
    );
    state.workspace.snapshot.as_mut().unwrap().studio.program = Some("Camera <b>One</b>".into());
    assert_eq!(
        observed_label(&state, &scene(), Instant::now()),
        Some(fl!(LANGUAGE_LOADER, "scene-card-program-label"))
    );
    assert!(binding_entry(&state, &OperatorAction::SaveReplay, Instant::now()).available);
    state.workspace.snapshot.as_mut().unwrap().replay_active = Some(false);
    assert!(!binding_entry(&state, &OperatorAction::SaveReplay, Instant::now()).available);
    state.workspace.pending = true;
    assert!(observed_label(&state, &mute, Instant::now()).is_none());
}

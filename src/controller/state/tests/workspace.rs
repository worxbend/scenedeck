//! Workspace generations, revisions and control availability.

use std::time::Instant;

use crate::controller::state::WorkspaceState;
use crate::domain::program::command::ProgramCommand;
use crate::domain::program::studio::{StudioMode, StudioState};
use crate::domain::test_support::revision::generation;

fn controllable_workspace(studio: Option<bool>) -> WorkspaceState {
    WorkspaceState {
        snapshot: Some(crate::domain::workspace::source::ControlSnapshot {
            scene: Some("Inspected scene".into()),
            studio: StudioState {
                mode: StudioMode::observed(studio, None),
                ..Default::default()
            },
            ..Default::default()
        }),
        observed_at: Some(Instant::now()),
        ..Default::default()
    }
}

#[test]
fn studio_and_virtual_camera_echoes_patch_the_snapshot_and_mark_dirty() {
    let mut workspace = WorkspaceState {
        snapshot: Some(Default::default()),
        ..Default::default()
    };
    let at = Instant::now();
    workspace.observe_studio_mode(true, at);
    assert_eq!(workspace.scene_control_observation, Some((true, at)));
    assert_eq!(
        workspace.snapshot.as_ref().unwrap().studio.mode.enabled(),
        Some(true)
    );
    workspace.dirty = false;
    workspace.observe_virtual_camera(Some(false), at);
    assert_eq!(
        workspace.virtual_camera_observation,
        Some((Some(false), at))
    );
    assert_eq!(
        workspace.snapshot.as_ref().unwrap().virtual_camera_active,
        Some(false)
    );
    assert!(workspace.dirty);
}

#[test]
fn a_studio_mode_echo_keeps_the_preview_only_while_studio_mode_stays_on() {
    let mut workspace = controllable_workspace(Some(true));
    let preview = |workspace: &WorkspaceState| {
        let snapshot = workspace.snapshot.as_ref().unwrap();
        snapshot.studio.mode.preview().cloned()
    };
    workspace.snapshot.as_mut().unwrap().studio.mode = StudioMode::On {
        preview: Some("Next".into()),
    };
    workspace.observe_studio_mode(true, Instant::now());
    assert_eq!(preview(&workspace).as_deref(), Some("Next"));
    workspace.observe_studio_mode(false, Instant::now());
    assert_eq!(preview(&workspace), None);
    workspace.observe_studio_mode(true, Instant::now());
    assert_eq!(preview(&workspace), None, "an older Preview never returns");
}

#[test]
fn every_visible_workspace_mutation_advances_the_revision() {
    let mut workspace = WorkspaceState::default();
    workspace.log(
        crate::domain::reporting::activity::ActivityOrigin::Failed,
        "stream failed".into(),
        0,
    );
    assert_eq!(workspace.revision(), 1, "log entries are rendered");

    workspace.mark_dirty();
    assert!(workspace.dirty);
    assert_eq!(workspace.revision(), 2);

    workspace.dirty = false;
    workspace.invalidate_controls();
    assert!(workspace.dirty);
    assert_eq!(workspace.revision(), 3);
}

#[test]
fn workspace_generation_rejects_old_and_out_of_order_results() {
    let mut workspace = WorkspaceState {
        epoch: generation(7),
        sequence: generation(12),
        loading: true,
        pending: true,
        selected_scene: Some("Old scene".into()),
        selected_input: Some("Old input".into()),
        snapshot: Some(crate::domain::workspace::source::ControlSnapshot::default()),
        observed_at: Some(std::time::Instant::now()),
        screenshot: Some("old image".into()),
        ..Default::default()
    };
    assert!(workspace.accepts(generation(7), generation(12)));
    assert!(!workspace.accepts(generation(7), generation(11)));
    assert!(!workspace.accepts(generation(6), generation(12)));
    workspace.invalidate(0);
    assert!(!workspace.accepts(generation(7), generation(12)));
    assert!(workspace.accepts(generation(8), generation(13)));
    assert!(!workspace.loading);
    assert!(!workspace.pending);
    assert!(workspace.snapshot.is_none());
    assert!(workspace.observed_at.is_none());
    assert!(workspace.screenshot.is_none());
    assert!(workspace.selected_scene.is_none());
    assert!(workspace.selected_input.is_none());
}

#[test]
fn source_inspection_retains_its_scene_when_program_changes() {
    let mut workspace = controllable_workspace(Some(false));
    workspace.select_input(Some("Caption".into()));
    assert_eq!(workspace.selected_scene.as_deref(), Some("Inspected scene"));
    workspace.snapshot.as_mut().unwrap().studio.program = Some("New Program".into());
    workspace.select_input(Some("Camera".into()));
    assert_eq!(workspace.selected_scene.as_deref(), Some("Inspected scene"));
    assert_eq!(workspace.selected_input.as_deref(), Some("Camera"));
    workspace.invalidate(0);
    assert!(workspace.selected_scene.is_none());
    assert!(workspace.selected_input.is_none());
}

#[test]
fn workspace_failed_read_disables_recent_cached_controls() {
    let mut workspace = controllable_workspace(Some(false));
    assert!(workspace.can_control(Instant::now()));
    assert!(workspace
        .scene_action(&"Target".into(), Instant::now())
        .is_some());
    workspace.fail_read("Target read failed".into());
    assert!(
        workspace.snapshot.is_some(),
        "last-known display data may be retained"
    );
    assert!(!workspace.can_control(Instant::now()));
    assert!(workspace
        .scene_action(&"Target".into(), Instant::now())
        .is_none());
    assert!(workspace.observed_at.is_none());
    assert_eq!(workspace.error.as_deref(), Some("Target read failed"));
    workspace.error = None;
    assert!(
        !workspace.can_control(Instant::now()),
        "clearing an error is not a fresh observation"
    );
}

#[test]
fn global_toggle_availability_is_independent_and_retires_with_its_scope() {
    use crate::domain::{
        control::ControlAction,
        outputs::command::{GlobalToggle, OutputCommand},
        workspace::command::SourceCommand,
    };
    let mut workspace = controllable_workspace(Some(false));
    workspace.snapshot.as_mut().unwrap().virtual_camera_active = Some(false);
    workspace.observe_global_controls();
    workspace.pending = true;
    workspace.loading = true;
    workspace.dirty = true;
    workspace.observed_at = None;
    workspace.active_action = Some(ControlAction::Source(SourceCommand::SetText {
        input: "Caption".into(),
        text: "Edit".into(),
    }));
    for toggle in [GlobalToggle::StudioMode, GlobalToggle::VirtualCamera] {
        assert_eq!(workspace.toggle_value(toggle, Instant::now()), Some(false));
        assert!(!workspace.toggle_pending(toggle));
    }
    workspace
        .queued_toggles
        .push_back(ControlAction::Output(OutputCommand::SetVirtualCamera(true)));
    assert!(workspace.toggle_pending(GlobalToggle::VirtualCamera));
    assert!(!workspace.toggle_pending(GlobalToggle::StudioMode));
    workspace.virtual_camera_observation = Some((
        Some(false),
        Instant::now() - std::time::Duration::from_secs(31),
    ));
    assert_eq!(
        workspace.toggle_value(GlobalToggle::VirtualCamera, Instant::now()),
        None
    );
    assert_eq!(
        workspace.toggle_value(GlobalToggle::StudioMode, Instant::now()),
        Some(false)
    );
    workspace.invalidate(0);
    assert!(workspace.active_action.is_none() && workspace.queued_toggles.is_empty());
    assert_eq!(
        workspace.toggle_value(GlobalToggle::StudioMode, Instant::now()),
        None
    );
    assert_eq!(
        workspace.toggle_value(GlobalToggle::VirtualCamera, Instant::now()),
        None
    );
}

#[test]
fn workspace_scene_action_requires_known_studio_mode() {
    use crate::domain::control::ControlAction;
    let unknown = controllable_workspace(None);
    assert!(unknown
        .scene_action(&"Target".into(), Instant::now())
        .is_none());
    assert!(WorkspaceState::default()
        .scene_action(&"Target".into(), Instant::now())
        .is_none());
    assert_eq!(
        controllable_workspace(Some(false)).scene_action(&"Target".into(), Instant::now()),
        Some(ControlAction::Program(ProgramCommand::ActivateScene {
            scene: "Target".into(),
            studio_enabled: false
        }))
    );
    assert_eq!(
        controllable_workspace(Some(true)).scene_action(&"Target".into(), Instant::now()),
        Some(ControlAction::Program(ProgramCommand::ActivateScene {
            scene: "Target".into(),
            studio_enabled: true
        }))
    );
}

#[test]
fn scene_controls_survive_scene_readback_but_reject_mode_changes_failures_and_other_actions() {
    for studio in [false, true] {
        let mut workspace = controllable_workspace(Some(studio));
        workspace.observe_scene_controls();
        workspace.loading = true;
        workspace.pending = true;
        workspace.pending_scene = Some("First".into());
        workspace.observed_at = None;
        workspace.dirty = true; // Program echo requires source membership readback.
        assert_eq!(
            workspace.scene_action(&"Next".into(), Instant::now()),
            Some(crate::domain::control::ControlAction::Program(
                ProgramCommand::ActivateScene {
                    scene: "Next".into(),
                    studio_enabled: studio,
                }
            ))
        );
        workspace.pending_scene = None;
        assert!(
            workspace
                .scene_action(&"Next".into(), Instant::now())
                .is_none(),
            "another mutation owns the workspace"
        );
        workspace.pending = false;
        workspace.invalidate_controls();
        assert!(
            workspace
                .scene_action(&"Next".into(), Instant::now())
                .is_none(),
            "an OBS mode change must invalidate cached scene controls"
        );
        workspace.dirty = false;
        workspace.observed_at = Some(Instant::now());
        workspace.observe_scene_controls();
        workspace.fail_read("read failed".into());
        assert!(workspace
            .scene_action(&"Next".into(), Instant::now())
            .is_none());
        workspace.error = None;
        workspace.scene_control_observation =
            Some((studio, Instant::now() - std::time::Duration::from_secs(31)));
        assert!(workspace
            .scene_action(&"Next".into(), Instant::now())
            .is_none());
        workspace.invalidate(0);
        assert!(workspace.scene_control_observation.is_none());
    }
}

#[test]
fn background_read_keeps_recent_controls_available_but_never_revives_invalid_data() {
    let mut workspace = controllable_workspace(Some(false));
    workspace.loading = true;
    assert!(workspace.can_control(Instant::now()));
    assert!(workspace
        .scene_action(&"Target".into(), Instant::now())
        .is_some());
    workspace.dirty = true;
    assert!(!workspace.can_control(Instant::now()));
    workspace.dirty = false;
    workspace.observed_at = None;
    assert!(!workspace.can_control(Instant::now()));
    workspace.observed_at = Some(Instant::now());
    workspace.pending = true;
    assert!(!workspace.can_control(Instant::now()));
}

#[test]
fn workspace_scene_actions_reject_busy_stale_and_failed_observations_in_both_modes() {
    type Invalidate = fn(&mut WorkspaceState);
    let cases: [(&str, Invalidate); 5] = [
        ("dirty", |state| state.dirty = true),
        ("pending", |state| state.pending = true),
        ("failed", |state| state.error = Some("Read failed".into())),
        ("expired", |state| {
            state.observed_at = Some(Instant::now() - std::time::Duration::from_secs(31))
        }),
        ("unobserved", |state| state.observed_at = None),
    ];
    for studio in [false, true] {
        for (name, invalidate) in cases {
            let mut state = controllable_workspace(Some(studio));
            assert!(state
                .scene_action(&"Target".into(), Instant::now())
                .is_some());
            invalidate(&mut state);
            assert!(
                !state.can_control(Instant::now()),
                "{name} state must disable controls"
            );
            assert!(
                state
                    .scene_action(&"Target".into(), Instant::now())
                    .is_none(),
                "{name} state dispatched in studio={studio}"
            );
        }
    }
}

#[test]
fn control_freshness_is_judged_at_the_instant_the_caller_passes() {
    use crate::domain::outputs::command::GlobalToggle;
    use std::time::Duration;
    let mut workspace = controllable_workspace(Some(false));
    let observed = workspace.observed_at.unwrap();
    workspace.snapshot.as_mut().unwrap().virtual_camera_active = Some(true);
    workspace.observe_global_controls();
    let fresh = observed + Duration::from_millis(30_999);
    let stale = observed + Duration::from_millis(31_000);
    let earlier = observed - Duration::from_millis(1);

    for now in [observed, fresh] {
        assert!(workspace.can_control(now));
        assert_eq!(workspace.scene_studio_mode(now), Some(false));
        let toggle = workspace.toggle_value(GlobalToggle::VirtualCamera, now);
        assert_eq!(toggle, Some(true));
        assert!(workspace.scene_action(&"Target".into(), now).is_some());
    }
    // A caller's instant from before the read cannot vouch for it.
    for now in [earlier, stale] {
        assert!(!workspace.can_control(now));
        assert_eq!(workspace.scene_studio_mode(now), None);
        let toggle = workspace.toggle_value(GlobalToggle::VirtualCamera, now);
        assert_eq!(toggle, None);
        assert!(workspace.scene_action(&"Target".into(), now).is_none());
    }
}

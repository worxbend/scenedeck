//! GTK-side scoped OBS workspace commands.

use std::time::Instant;

use crate::controller::command::AppCommand;
use crate::domain::connection::status::ObsStatus;
use crate::domain::{
    audio::command::AudioCommand,
    control::ControlAction,
    kernel::identity::{InputName, ObsUuid, SceneName},
    outputs::command::OutputCommand,
    program::command::ProgramCommand,
    reporting::activity::ActivityOrigin,
    workspace::{command::SourceCommand, request::WorkspaceRequest},
};
use crate::fl;
use crate::infra::clock::Now;
use crate::infra::i18n::LANGUAGE_LOADER;
use crate::ui::navigation::NavigationContext;

fn action_description(action: &ControlAction) -> String {
    match action {
        ControlAction::Program(command) => program_description(command),
        ControlAction::Output(command) => output_description(command),
        ControlAction::Audio(command) => audio_description(command),
        ControlAction::Source(command) => source_description(command),
    }
}

fn program_description(command: &ProgramCommand) -> String {
    match command {
        ProgramCommand::ActivateScene {
            scene,
            studio_enabled: true,
        } => {
            fl!(LANGUAGE_LOADER, "control-preview", scene = scene.as_str())
        }
        ProgramCommand::SetProgram(scene)
        | ProgramCommand::ActivateScene {
            scene,
            studio_enabled: false,
        } => {
            fl!(LANGUAGE_LOADER, "control-program", scene = scene.as_str())
        }
        ProgramCommand::Take => fl!(LANGUAGE_LOADER, "control-take"),
        ProgramCommand::SetStudioMode(_) => fl!(LANGUAGE_LOADER, "control-studio"),
        ProgramCommand::SetTransition(name) => fl!(
            LANGUAGE_LOADER,
            "activity-named",
            action = fl!(LANGUAGE_LOADER, "control-transition"),
            name = name.as_str()
        ),
        ProgramCommand::SetTransitionDuration(duration) => fl!(
            LANGUAGE_LOADER,
            "activity-duration",
            action = fl!(LANGUAGE_LOADER, "control-duration"),
            milliseconds = i64::from(*duration).to_string()
        ),
    }
}

fn output_description(command: &OutputCommand) -> String {
    match command {
        OutputCommand::SetRecordingPaused(true) => fl!(LANGUAGE_LOADER, "control-pause"),
        OutputCommand::SetRecordingPaused(false) => fl!(LANGUAGE_LOADER, "control-resume"),
        OutputCommand::SplitRecording => fl!(LANGUAGE_LOADER, "control-split"),
        OutputCommand::RecordChapter(_) => fl!(LANGUAGE_LOADER, "control-chapter"),
        OutputCommand::SetReplayActive(true) => fl!(LANGUAGE_LOADER, "control-replay-start"),
        OutputCommand::SetReplayActive(false) => fl!(LANGUAGE_LOADER, "control-replay-stop"),
        OutputCommand::SaveReplay => fl!(LANGUAGE_LOADER, "control-replay-save"),
        OutputCommand::SetVirtualCamera(true) => fl!(LANGUAGE_LOADER, "control-camera-start"),
        OutputCommand::SetVirtualCamera(false) => fl!(LANGUAGE_LOADER, "control-camera-stop"),
    }
}

fn audio_description(command: &AudioCommand) -> String {
    match command {
        AudioCommand::Mute { input, .. } => {
            fl!(
                LANGUAGE_LOADER,
                "audio-source-mute",
                source = input.as_str()
            )
        }
        AudioCommand::Volume { input, db } => fl!(
            LANGUAGE_LOADER,
            "activity-volume",
            action = fl!(
                LANGUAGE_LOADER,
                "audio-source-volume",
                source = input.as_str()
            ),
            decibels = format!("{:.1}", f64::from(*db))
        ),
        AudioCommand::Monitoring { input, .. }
        | AudioCommand::SyncOffset { input, .. }
        | AudioCommand::Balance { input, .. }
        | AudioCommand::Tracks { input, .. } => fl!(
            LANGUAGE_LOADER,
            "activity-named",
            action = fl!(LANGUAGE_LOADER, "control-advanced-audio"),
            name = input.as_str()
        ),
    }
}

fn source_description(command: &SourceCommand) -> String {
    match command {
        SourceCommand::SetText { input, .. } => fl!(
            LANGUAGE_LOADER,
            "activity-named",
            action = fl!(LANGUAGE_LOADER, "control-text-save"),
            name = input.as_str()
        ),
        SourceCommand::SetFilterEnabled { input, filter, .. } => fl!(
            LANGUAGE_LOADER,
            "activity-filter",
            action = fl!(LANGUAGE_LOADER, "control-filters"),
            input = input.as_str(),
            filter = filter.as_str()
        ),
        SourceCommand::Media { input, .. } => fl!(
            LANGUAGE_LOADER,
            "activity-named",
            action = fl!(LANGUAGE_LOADER, "control-media"),
            name = input.as_str()
        ),
        SourceCommand::SeekMedia { input, .. } => fl!(
            LANGUAGE_LOADER,
            "activity-named",
            action = fl!(LANGUAGE_LOADER, "control-media-seek"),
            name = input.as_str()
        ),
        SourceCommand::SetItemEnabled { owner, item_id, .. } => fl!(
            LANGUAGE_LOADER,
            "activity-item",
            action = fl!(LANGUAGE_LOADER, "workflow-check-item"),
            owner = owner.as_str(),
            item = item_id.to_string()
        ),
    }
}

fn request(
    nav: &NavigationContext,
    screenshot: bool,
    action: Option<&ControlAction>,
    now: Instant,
) -> Option<WorkspaceRequest> {
    if !nav.is_current() {
        return None;
    }
    let mut state = nav.state.borrow_mut();
    let scene = match action {
        Some(ControlAction::Program(ProgramCommand::ActivateScene { scene, .. })) => {
            Some(scene.clone())
        }
        _ => None,
    };
    if !matches!(state.obs_status, ObsStatus::Connected { .. })
        || (state.workspace.pending
            && !(scene.is_some() && state.workspace.pending_scene.is_some()))
        || (action.is_none() && state.workspace.active_action.is_some())
    {
        return None;
    }
    let scope = state.workflow_scope().clone();
    if !scope.has_collection() {
        return None;
    }
    state.workspace.sequence.advance();
    if state.workspace.can_control(now) {
        state.workspace.observe_global_controls();
    }
    // Clearing the refresh request flag must not make invalidated data fresh.
    // Mutations also need a new readback before value-dependent controls resume.
    if state.workspace.dirty || action.is_some() {
        state.workspace.observed_at = None;
    }
    if matches!(
        action,
        Some(ControlAction::Program(ProgramCommand::SetStudioMode(_)))
    ) {
        state.workspace.scene_control_observation = None;
    }
    if matches!(
        action,
        Some(ControlAction::Output(OutputCommand::SetVirtualCamera(_)))
    ) {
        state.workspace.virtual_camera_observation = None;
    }
    state.workspace.loading = true;
    state.workspace.pending = action.is_some();
    state.workspace.pending_scene = scene;
    state.workspace.active_action = action.cloned();
    state.workspace.touch();
    state.workspace.dirty = false;
    state.workspace.error = None;
    let workspace = &state.workspace;
    Some(WorkspaceRequest {
        operator_reads: operator_reads(&state),
        target_uuid: None,
        epoch: workspace.epoch,
        sequence: workspace.sequence,
        scope,
        scene: workspace.selected_scene.clone(),
        input: workspace.selected_input.clone(),
        include_sources: state.current_page == crate::controller::state::Page::Sources,
        screenshot,
        result_id: None,
    })
}

fn operator_reads(
    state: &crate::controller::state::AppState,
) -> Vec<crate::domain::workspace::operator_input::InputRead> {
    let mut operator_reads = Vec::new();
    for binding in state
        .registry
        .action_bindings
        .iter()
        .filter(|binding| binding.enabled)
    {
        if let Some(read) =
            crate::domain::workspace::operator_input::InputRead::for_action(&binding.action)
        {
            read.merge_into(&mut operator_reads);
        }
    }
    for (_, target) in &state.workspace.operator_inspections {
        crate::domain::workspace::operator_input::InputRead {
            target: target.clone(),
            media: true,
            filters: true,
        }
        .merge_into(&mut operator_reads);
    }
    for pin in state
        .registry
        .quick_actions
        .iter()
        .filter(|pin| pin.enabled)
    {
        if let Some(read) =
            crate::domain::workspace::operator_input::InputRead::for_action(&pin.action)
        {
            read.merge_into(&mut operator_reads);
        }
    }
    operator_reads
}

pub fn refresh(nav: &NavigationContext) {
    if !nav.is_current() {
        return;
    }
    if let Some(request) = request(nav, false, None, Instant::now()) {
        nav.dispatch(AppCommand::ReadWorkspace(request));
    }
}
pub fn inspect_scene(nav: &NavigationContext, scene: Option<SceneName>) {
    if !nav.is_current() {
        return;
    }
    {
        let mut state = nav.state.borrow_mut();
        if state.workspace.pending {
            return;
        }
        state.workspace.selected_scene = scene.clone();
        state.workspace.observed_at = None;
        if let Some(snapshot) = &mut state.workspace.snapshot {
            snapshot.scene = scene;
            snapshot.items.clear();
        }
        state.workspace.selected_input = None;
        state.workspace.detail = None;
        state.workspace.usage.clear();
        state.workspace.screenshot = None;
        state.workspace.touch();
    }
    refresh(nav);
}
pub fn inspect_input(nav: &NavigationContext, input: Option<InputName>) {
    if !nav.is_current() {
        return;
    }
    {
        let mut state = nav.state.borrow_mut();
        if state.workspace.pending {
            return;
        }
        state.workspace.select_input(input);
    }
    refresh(nav);
}
pub fn act(nav: &NavigationContext, action: ControlAction) {
    if !nav.is_current() {
        return;
    }
    let expected_text = nav
        .state
        .borrow()
        .workspace
        .detail
        .as_ref()
        .and_then(|detail| detail.text.clone());
    act_expected(nav, action, expected_text, None);
}

pub fn save_text(nav: &NavigationContext, input: InputName, text: String, expected: String) {
    if !nav.is_current() {
        return;
    }
    act_expected(
        nav,
        SourceCommand::SetText { input, text }.into(),
        Some(expected),
        None,
    );
}

pub fn act_identified(
    nav: &NavigationContext,
    action: ControlAction,
    target_uuid: Option<ObsUuid>,
) {
    act_expected(nav, action, None, target_uuid);
}

fn act_expected(
    nav: &NavigationContext,
    action: ControlAction,
    expected_text: Option<String>,
    target_uuid: Option<ObsUuid>,
) {
    if !nav.is_current() {
        return;
    }
    let now = Now::capture();
    {
        let mut state = nav.state.borrow_mut();
        let toggle_ready = if let Some(toggle) = action.global_toggle() {
            if state.workspace.toggle_pending(toggle) {
                return;
            }
            let ready = state.workspace.toggle_value(toggle, now.instant).is_some();
            if ready && (state.workspace.pending || state.workspace.active_action.is_some()) {
                // Do not supersede an unrelated admitted write. Retain one
                // explicit intent per toggle and dispatch after its readback.
                state.workspace.queued_toggles.push_back(action);
                state.workspace.touch();
                return;
            }
            ready
        } else {
            false
        };
        let scene_ready = match &action {
            ControlAction::Program(ProgramCommand::ActivateScene { scene, .. }) => {
                state.workspace.scene_action(scene, now.instant).as_ref() == Some(&action)
            }
            _ => false,
        };
        if state.workspace.pending && !scene_ready {
            return;
        }
        if !scene_ready && !toggle_ready && !state.workspace.can_control(now.instant) {
            drop(state);
            refresh(nav);
            return;
        }
    }
    if let Some(mut request) = request(nav, false, Some(&action), now.instant) {
        request.target_uuid = target_uuid;
        use crate::domain::outputs::output_result::OutputResultKind;
        let kind = match &action {
            ControlAction::Output(OutputCommand::SaveReplay) => Some(OutputResultKind::ReplaySave),
            ControlAction::Output(OutputCommand::SplitRecording) => {
                Some(OutputResultKind::RecordingSplit)
            }
            ControlAction::Output(OutputCommand::RecordChapter(_)) => {
                Some(OutputResultKind::RecordingChapter)
            }
            _ => None,
        };
        {
            let mut state = nav.state.borrow_mut();
            if let Some(kind) = kind {
                let scope = request.scope.clone();
                request.result_id = Some(state.workspace.output_results.request(kind, scope, now));
            }
            let description = action_description(&action);
            state
                .workspace
                .log(ActivityOrigin::Requested, description, now.unix_ms);
        }
        nav.dispatch(AppCommand::WorkspaceAction {
            request,
            action,
            expected_text,
        });
    }
}

/// Finish an unrelated command before submitting a queued global toggle.
pub(super) fn dispatch_queued_toggle(nav: &NavigationContext) {
    let now = Now::capture();
    let action = {
        let mut state = nav.state.borrow_mut();
        if state.workspace.pending || state.workspace.loading {
            return;
        }
        if let Some(toggle) = state
            .workspace
            .queued_toggles
            .front()
            .and_then(|action| action.global_toggle())
        {
            if state.workspace.toggle_value(toggle, now.instant).is_none() {
                if state.workspace.dirty {
                    drop(state);
                    refresh(nav);
                    return;
                }
                // A failed/unsupported observation cannot authorize a queued
                // toggle. Report it instead of leaving an endless busy state.
                state.workspace.queued_toggles.clear();
                let message = fl!(LANGUAGE_LOADER, "control-stale");
                state.workspace.result.clone_from(&message);
                state
                    .workspace
                    .log(ActivityOrigin::Failed, message, now.unix_ms);
                return;
            }
        }
        state.workspace.queued_toggles.pop_front()
    };
    if let Some(action) = action {
        act(nav, action);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn pinned_properties_share_reads_with_bindings_and_independent_inspectors() {
        use crate::domain::{
            kernel::{
                identity::{ActionTarget, ObsUuid},
                keystroke::Modifiers,
            },
            workspace::{
                action_shortcut::{ActionBinding, ActionShortcut},
                operator_action::{OperatorAction, OperatorPin},
            },
        };
        let mut state = super::super::action_catalog::tests::connected();
        state.workspace.selected_input = Some("Sources editor".into());
        let target = ActionTarget {
            name: "Clip".into(),
            uuid: ObsUuid::parse("clip-1"),
        };
        state.registry.action_bindings.insert_stored(ActionBinding {
            action: OperatorAction::SetFilterEnabled {
                target: target.clone(),
                filter: "Crop".into(),
                enabled: true,
            },
            shortcut: ActionShortcut {
                key: "F8".into(),
                modifiers: Modifiers::NONE,
            },
            enabled: true,
        });
        state.registry.quick_actions = vec![
            OperatorPin {
                action: OperatorAction::RestartMedia {
                    target: target.clone(),
                },
                enabled: true,
            },
            OperatorPin {
                action: OperatorAction::ToggleFilter {
                    target: ActionTarget {
                        name: "Renamed".into(),
                        uuid: ObsUuid::parse("clip-1"),
                    },
                    filter: "Crop".into(),
                },
                enabled: true,
            },
            OperatorPin {
                action: OperatorAction::RestartMedia {
                    target: ActionTarget {
                        name: "Disabled".into(),
                        uuid: None,
                    },
                },
                enabled: false,
            },
        ]
        .into();
        state.workspace.inspect_operator_input(target);
        let reads = super::operator_reads(&state);
        assert_eq!(reads.len(), 1);
        assert!(reads[0].media && reads[0].filters);
        assert_eq!(
            state.workspace.selected_input.as_deref(),
            Some("Sources editor")
        );
        state.registry.action_bindings.clear();
        state.workspace.operator_inspections.clear();
        assert_eq!(
            super::operator_reads(&state),
            reads,
            "enabled pins alone retain their property requirements"
        );
    }
}

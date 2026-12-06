//! One operating snapshot of scenes, studio state and source items.

use obws::responses::StatusCode;

use crate::domain::kernel::identity::SceneName;
use crate::domain::program::studio::StudioMode;
use crate::domain::workspace::source::{ControlSnapshot, InventoryReadWarning};
use crate::infra::error::AppError;

use crate::obs::mapper;

use super::super::error::{from_gate, warning_detail};
use super::super::requests::GateError;

impl super::ObsClient {
    /// Read a bounded, explicitly scoped operating snapshot.
    ///
    /// The scene list and the six facility reads do not depend on each other,
    /// so they share one wait. A missing scene list still fails the snapshot.
    /// Each other failure is a warning, except a replay buffer or virtual cam
    /// that OBS reports as absent.
    pub(crate) async fn get_control_snapshot(
        &self,
        scene: Option<&SceneName>,
        include_sources: bool,
    ) -> Result<ControlSnapshot, AppError> {
        let client = &self.inner;
        let gate = &self.requests;
        let scenes = client.scenes();
        let ui = client.ui();
        let transition_api = client.transitions();
        let replay_api = client.replay_buffer();
        let camera_api = client.virtual_cam();
        let (scene_list, studio_mode, transitions, transition, replay, last_replay, virtual_cam) = tokio::join!(
            gate.run(scenes.list()),
            gate.run(ui.studio_mode_enabled()),
            gate.run(transition_api.list()),
            gate.run(transition_api.current()),
            gate.run(replay_api.status()),
            gate.run(replay_api.last_replay()),
            gate.run(camera_api.status()),
        );
        let mut scene_list = scene_list.map_err(|error| from_gate("GetSceneList", error))?;
        let preview = scene_list
            .current_preview_scene
            .take()
            .map(|preview| preview.name.into());
        let inventory = mapper::map_scenes(scene_list);
        let mut snapshot = ControlSnapshot {
            scenes: inventory.scenes,
            ..Default::default()
        };
        snapshot.studio.program = inventory.current_id;
        snapshot.scene = scene.cloned().or_else(|| snapshot.studio.program.clone());
        snapshot.studio.mode = StudioMode::observed(
            accepted(&mut snapshot.warnings, "GetStudioModeEnabled", studio_mode),
            preview,
        );
        if let Some(transitions) = accepted(
            &mut snapshot.warnings,
            "GetSceneTransitionList",
            transitions,
        ) {
            snapshot.studio.transitions = mapper::map_transitions(transitions);
        }
        if let Some(transition) = accepted(
            &mut snapshot.warnings,
            "GetCurrentSceneTransition",
            transition,
        ) {
            snapshot.studio.transition = Some(mapper::map_current_transition(transition));
        }
        snapshot.replay_active =
            accepted_output(&mut snapshot.warnings, "GetReplayBufferStatus", replay);
        snapshot.last_replay_path = accepted_output(
            &mut snapshot.warnings,
            "GetLastReplayBufferReplay",
            last_replay,
        )
        .filter(|path| !path.is_empty());
        snapshot.virtual_camera_active =
            accepted_output(&mut snapshot.warnings, "GetVirtualCamStatus", virtual_cam);
        if let Some(scene) = snapshot.scene.as_ref().filter(|_| include_sources) {
            let (items, warnings) = self.scan_source_items(scene, 4096).await;
            snapshot.items = items;
            snapshot.warnings.extend(warnings);
        }
        Ok(snapshot)
    }
}

fn accepted<T>(
    warnings: &mut Vec<InventoryReadWarning>,
    request: &'static str,
    result: Result<T, GateError>,
) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(error) => {
            record_read_failure(warnings, request, &error);
            None
        }
    }
}

/// Replay buffer and virtual cam reads fail when that output does not exist,
/// and the last saved replay also fails while the buffer is stopped. Both are
/// ordinary setups, so the snapshot leaves the value unknown and stays quiet.
fn accepted_output<T>(
    warnings: &mut Vec<InventoryReadWarning>,
    request: &'static str,
    result: Result<T, GateError>,
) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(error) if output_is_absent(&error) => None,
        Err(error) => {
            record_read_failure(warnings, request, &error);
            None
        }
    }
}

fn output_is_absent(error: &GateError) -> bool {
    matches!(
        error,
        GateError::Upstream(obws::error::Error::Api {
            code: StatusCode::InvalidResourceState
                | StatusCode::OutputNotRunning
                | StatusCode::OutputDisabled,
            ..
        })
    )
}

fn record_read_failure(
    warnings: &mut Vec<InventoryReadWarning>,
    request: &'static str,
    error: &GateError,
) {
    warnings.push(InventoryReadWarning::ReadFailed {
        detail: format!("{request}: {}", warning_detail(error)),
    });
}

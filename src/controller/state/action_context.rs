//! The domain view of `AppState` that operator actions resolve against.

use std::time::Instant;

use super::{AppState, RegistryStatus};
use crate::domain::control::resolution::{Readiness, ResolutionContext};

impl AppState {
    /// What the operating view knows now, for resolving and observing
    /// operator actions.
    pub(crate) fn resolution_context(&self, now: Instant) -> ResolutionContext<'_> {
        let workspace = &self.workspace;
        ResolutionContext {
            readiness: self.readiness(),
            observation_current: workspace.can_control(now),
            studio_mode: workspace.scene_studio_mode(now),
            capabilities: self.capabilities,
            scenes: &self.scene_inventory.scenes,
            scene_roles: (self.registry.scenes.iter())
                .filter_map(|(scene, entry)| Some((scene.as_str(), entry.role?)))
                .collect(),
            snapshot: workspace.snapshot.as_ref(),
            inputs: match &workspace.input_catalog {
                Some(Ok(inputs)) => inputs,
                Some(Err(_)) | None => &[],
            },
            audio: &workspace.audio,
            observations: &workspace.operator_inputs,
        }
    }

    /// A connected session names its collection, then the show curation for
    /// it loads.
    fn readiness(&self) -> Readiness {
        let collection_ready =
            self.obs_status.is_connected() && self.workflow_scope().has_collection();
        match (
            collection_ready,
            self.show_registry.status == RegistryStatus::Ready,
        ) {
            (false, _) => Readiness::Loading,
            (true, false) => Readiness::CollectionReady,
            (true, true) => Readiness::Ready,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controller::test_support::state::app_state;
    use crate::domain::connection::status::ObsStatus;
    use crate::domain::program::{
        role::SceneRole,
        studio::{StudioMode, StudioState},
    };
    use crate::domain::workspace::source::ControlSnapshot;
    use crate::storage::registry::SceneEntry;

    fn connected() -> AppState {
        let mut state = app_state();
        state.obs_status = ObsStatus::Connected {
            obs_version: "fixture".into(),
        };
        state.scope.set_collection(Some("Show"));
        state.show_registry.status = RegistryStatus::Ready;
        state.workspace.snapshot = Some(ControlSnapshot {
            studio: StudioState {
                mode: StudioMode::On { preview: None },
                ..Default::default()
            },
            ..Default::default()
        });
        state.workspace.observed_at = Some(Instant::now());
        state
    }

    #[test]
    fn readiness_follows_the_session_the_curation_and_the_observation() {
        let state = connected();
        let context = state.resolution_context(Instant::now());
        assert_eq!(context.readiness, Readiness::Ready);
        assert!(context.observation_current);
        assert_eq!(context.studio_mode, Some(true));

        for (unready, expected) in [
            (
                (|s: &mut AppState| s.obs_status = ObsStatus::Disconnected) as fn(&mut AppState),
                (Readiness::Loading, true),
            ),
            (|s| s.scope.set_collection(None), (Readiness::Loading, true)),
            (
                |s| s.show_registry.status = RegistryStatus::Loading,
                (Readiness::CollectionReady, true),
            ),
            (|s| s.workspace.pending = true, (Readiness::Ready, false)),
            (
                |s| s.workspace.observed_at = None,
                (Readiness::Ready, false),
            ),
        ] {
            let mut state = connected();
            unready(&mut state);
            let context = state.resolution_context(Instant::now());
            assert_eq!((context.readiness, context.observation_current), expected);
        }
    }

    #[test]
    fn only_assigned_roles_and_a_complete_inventory_cross_into_the_domain() {
        let mut state = connected();
        state.registry.scenes.insert(
            "Camera".into(),
            SceneEntry {
                role: Some(SceneRole::Primary),
                ..Default::default()
            },
        );
        state
            .registry
            .scenes
            .insert("Untagged".into(), SceneEntry::default());
        state.workspace.input_catalog = Some(Err("unavailable".into()));

        let context = state.resolution_context(Instant::now());
        assert_eq!(
            context.scene_roles.into_iter().collect::<Vec<_>>(),
            [("Camera", SceneRole::Primary)]
        );
        assert!(context.inputs.is_empty());
    }
}

//! One operating snapshot of scenes, studio state and source items.

use crate::domain::kernel::identity::SceneName;
use crate::domain::program::studio::StudioMode;
use crate::domain::workspace::source::ControlSnapshot;
use crate::infra::error::AppError;

use crate::obs::mapper;

use super::super::error::from_gate;

impl super::ObsClient {
    /// Read a bounded, explicitly scoped operating snapshot. Optional facilities can fail independently.
    pub async fn get_control_snapshot(
        &self,
        scene: Option<&SceneName>,
        include_sources: bool,
    ) -> Result<ControlSnapshot, AppError> {
        let mut scene_list = self
            .request(self.inner.scenes().list())
            .await
            .map_err(|error| from_gate("GetSceneList", error))?;
        let preview = scene_list.current_preview_scene.take();
        let inventory = mapper::map_scenes(scene_list);
        let mut snapshot = ControlSnapshot {
            scenes: inventory.scenes,
            ..Default::default()
        };
        snapshot.studio.program = inventory.current_id;
        snapshot.scene = scene.cloned().or_else(|| snapshot.studio.program.clone());
        let studio_mode = self.request(self.inner.ui().studio_mode_enabled()).await;
        let preview = preview.map(|s| s.name.into());
        snapshot.studio.mode = StudioMode::observed(studio_mode.ok(), preview);
        if let Ok(transitions) = self.request(self.inner.transitions().list()).await {
            snapshot.studio.transitions = transitions
                .transitions
                .into_iter()
                .map(|t| t.id.name.into())
                .collect();
        }
        if let Ok(transition) = self.request(self.inner.transitions().current()).await {
            snapshot.studio.transition = Some(mapper::map_current_transition(transition));
        }
        snapshot.replay_active = self.request(self.inner.replay_buffer().status()).await.ok();
        snapshot.last_replay_path = self
            .request(self.inner.replay_buffer().last_replay())
            .await
            .ok()
            .filter(|s| !s.is_empty());
        snapshot.virtual_camera_active = self.request(self.inner.virtual_cam().status()).await.ok();
        if let Some(scene) = snapshot.scene.as_ref().filter(|_| include_sources) {
            let (items, warnings) = self.scan_source_items(scene, 4096).await;
            snapshot.items = items;
            snapshot.warnings = warnings;
        }
        Ok(snapshot)
    }
}

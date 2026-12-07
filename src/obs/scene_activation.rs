//! Resolve scene clicks against authoritative Studio state, without replay.

use super::client::ObsClient;
use super::error::{from_gate, refused};
use crate::infra::error::{AppError, ObsRequestError};
use obws::requests::scenes::SceneId;

impl ObsClient {
    /// Reject changed/unknown mode rather than silently rerouting an old click.
    /// `valid` is checked by mutation admission immediately before first poll;
    /// callers must retain their invalidation ticket across the mode read.
    /// Visible inside `obs` only: `scene` is an `obws` id.
    pub(in crate::obs) async fn activate_scene_if<'a>(
        &self,
        scene: impl Into<SceneId<'a>>,
        studio_enabled: bool,
        valid: &(impl Fn() -> bool + Sync),
    ) -> Result<(), AppError> {
        let scene = scene.into();
        let authoritative = self
            .request(self.inner.ui().studio_mode_enabled())
            .await
            .map_err(|error| from_gate("GetStudioModeEnabled", error))?;
        if authoritative != studio_enabled {
            return Err(refused(ObsRequestError::SCENE_MODE));
        }
        let (request, sent) = if authoritative {
            (
                "SetCurrentPreviewScene",
                self.mutation(valid, self.inner.scenes().set_current_preview_scene(scene))
                    .await,
            )
        } else {
            (
                "SetCurrentProgramScene",
                self.mutation(valid, self.inner.scenes().set_current_program_scene(scene))
                    .await,
            )
        };
        sent.map_err(|error| from_gate(request, error))
    }
}

#[cfg(test)]
mod tests;

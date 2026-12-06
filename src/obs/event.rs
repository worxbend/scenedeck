//! OBS event stream boundary types.
//!
//! The controller consumes `ObsEvent` instead of raw `obws` event variants so
//! protocol-specific payloads remain contained in the OBS adapter layer.

use futures_util::StreamExt;

use crate::domain::audio::gain::{Decibels, LinearGain};
use crate::domain::audio::meter::InputLevels;
use crate::domain::kernel::identity::{InputRef, ObsUuid, SceneName, SceneRef};
use crate::domain::outputs::output::OutputStatus;
use crate::obs::mapper;

/// Owned OBS event stream that yields normalized SceneDeck events.
pub(crate) struct ObsEventStream {
    inner: obws::events::EventStream,
}

impl ObsEventStream {
    /// Wrap a raw `obws` event stream.
    pub(crate) const fn new(inner: obws::events::EventStream) -> Self {
        Self { inner }
    }

    /// Re-subscribe only after a request proves that a stream gap was not a
    /// transport close. obws 0.15 reports broadcast lag as `None` too.
    pub(crate) async fn recover(
        &mut self,
        client: &crate::obs::client::ObsClient,
    ) -> Result<(), crate::infra::error::AppError> {
        client.get_version().await?;
        self.inner = client
            .inner
            .events()
            .map_err(crate::infra::error::AppError::connection)?;
        Ok(())
    }

    /// Wait for the next event. `None` requires liveness probing, not an
    /// unconditional disconnect, because the dependency also uses it for lag.
    pub(crate) async fn next(&mut self) -> Option<ObsEvent> {
        self.inner.next().await.map(mapper::map_event)
    }
}

/// OBS-originated event normalized before it reaches the controller.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ObsEvent {
    /// Streaming output state changed.
    StreamStatusUpdated(OutputStatus),
    /// Recording output state changed.
    RecordStatusUpdated(OutputStatus),
    /// OBS program scene changed. The reference keeps the uuid OBS sent.
    CurrentProgramSceneChanged(SceneRef),
    /// An input's mute state changed.
    InputMuteChanged {
        /// The input, including the uuid OBS sent.
        input: InputRef,
        /// New mute state.
        muted: bool,
    },
    /// An input's volume changed. Both scales stay: OBS reports them together,
    /// and a boost above 0 dB is kept rather than clamped to the fader.
    InputVolumeChanged {
        /// The input, including the uuid OBS sent.
        input: InputRef,
        /// Linear volume multiplier as OBS reported it.
        volume_mul: LinearGain,
        /// Observed volume in decibels, including values outside the fader.
        volume_db: Decibels,
    },
    /// Volume-meter readings for every input OBS is currently metering.
    ///
    /// High volume: OBS sends this about twenty times a second while
    /// connected, and every one is disposable — the next reading replaces it.
    InputLevelsUpdated(Vec<InputLevels>),
    /// Input inventory changed and the active scene audio list should refresh.
    InputsChanged,
    /// Scene item membership changed and scene-derived audio should refresh.
    SceneItemsChanged,
    /// Visibility affects audio membership, but does not change graph edges.
    SceneItemVisibilityChanged,
    /// Active OBS profile changed.
    CurrentProfileChanged(String),
    /// OBS profile list changed.
    ProfileListChanged(Vec<String>),
    /// Active OBS scene collection changed.
    CurrentSceneCollectionChanged(String),
    /// OBS scene collection list changed.
    SceneCollectionListChanged(Vec<String>),
    /// OBS scene inventory changed.
    SceneListChanged,
    SceneRenamed {
        uuid: Option<ObsUuid>,
        old: SceneName,
        new: SceneName,
    },
    /// Native operating controls changed; refresh the current scope.
    ControlsChanged,
    /// Studio mode changes invalidate the meaning of scene activation.
    StudioModeChanged(bool),
    VirtualCameraChanged(Option<bool>),
    /// OBS confirmed an actual replay file save.
    ReplaySaved(String),
    /// Collection is changing; requests must pause until change completes.
    CollectionChanging,
    /// Event not relevant to the current UI state.
    Ignored,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::obs::testing::wire::{self, Reply};
    use serde_json::json;
    use std::time::Duration;
    use tokio::sync::oneshot;

    #[tokio::test]
    async fn broadcast_lag_recovers_after_liveness_without_disconnect() {
        let (listener, port) = wire::listen().await;
        let (burst, begin_burst) = oneshot::channel();
        let (fresh, begin_fresh) = oneshot::channel();
        let (finish, finished) = oneshot::channel();
        let server = tokio::spawn(async move {
            let mut socket = wire::accept(listener).await;
            let mut begin_burst = Some(begin_burst);
            let version = Reply::Ok(wire::version(&[]));
            let meters = wire::event("InputVolumeMeters", 65536, json!({"inputs":[]}));
            for index in 0..3 {
                let request = wire::read_json(&mut socket).await;
                assert_eq!(request["d"]["requestType"], "GetVersion");
                wire::send_json(&mut socket, &wire::response(&request, &version)).await;
                if index == 0 {
                    begin_burst.take().unwrap().await.unwrap();
                    for _ in 0..256 {
                        wire::send_json(&mut socket, &meters).await;
                    }
                }
            }
            begin_fresh.await.unwrap();
            wire::send_json(&mut socket, &meters).await;
            finished.await.unwrap();
        });
        let (client, mut events) = crate::obs::testing::connect_loopback(port).await.unwrap();
        burst.send(()).unwrap();
        client.get_version().await.unwrap();
        assert!(
            events.next().await.is_none(),
            "fixture must exercise actual pinned-library lag"
        );
        tokio::time::timeout(Duration::from_secs(2), events.recover(&client))
            .await
            .unwrap()
            .unwrap();
        fresh.send(()).unwrap();
        assert_eq!(
            tokio::time::timeout(Duration::from_secs(2), events.next())
                .await
                .unwrap(),
            Some(ObsEvent::InputLevelsUpdated(Vec::new()))
        );
        finish.send(()).unwrap();
        server.await.unwrap();
    }
}

//! OBS event stream boundary types.
//!
//! The controller consumes `ObsEvent` instead of raw `obws` event variants so
//! protocol-specific payloads remain contained in the OBS adapter layer.

use std::time::Duration;

use futures_util::StreamExt;

use crate::domain::audio::gain::{Decibels, LinearGain};
use crate::domain::audio::meter::InputLevels;
use crate::domain::kernel::identity::{InputRef, ObsUuid, SceneName, SceneRef};
use crate::domain::outputs::output::OutputStatus;
use crate::infra::error::AppError;
use crate::obs::client::ObsClient;
use crate::obs::mapper;

/// obws 0.15 reports broadcast lag as the end of the stream and drops the
/// skip count. A gap proven by a live request uses this until the library
/// reports how many events it skipped.
const UNREPORTED_SKIP: u64 = 0;

/// Owned OBS event stream that yields normalized SceneDeck events.
pub(crate) struct ObsEventStream {
    inner: obws::events::EventStream,
}

impl ObsEventStream {
    /// Wrap a raw `obws` event stream. Visible inside `obs` only: the
    /// argument is an `obws` type.
    pub(in crate::obs) const fn new(inner: obws::events::EventStream) -> Self {
        Self { inner }
    }

    /// The next event, or why the stream did not yield one.
    ///
    /// `probe` bounds the live request that separates a broadcast gap from a
    /// closed socket. obws 0.15 reports both as the end of the stream.
    pub(crate) async fn next(&mut self, client: &ObsClient, probe: Duration) -> StreamStep {
        match self.inner.next().await {
            Some(event) => {
                let event = mapper::map_event(event);
                // OBS has no video-settings event. A profile or collection
                // change is the signal that the cached frame rate may be stale.
                if matches!(
                    event,
                    ObsEvent::CurrentProfileChanged(_) | ObsEvent::CurrentSceneCollectionChanged(_)
                ) {
                    client.invalidate_video_settings();
                }
                StreamStep::Event(event)
            }
            None => self.classify_end(client, probe).await,
        }
    }

    /// Re-subscribe only after a request proves the gap was not a close.
    async fn recover(&mut self, client: &ObsClient) -> Result<(), AppError> {
        client.get_version().await?;
        self.inner = client
            .inner
            .events()
            .map_err(crate::infra::error::AppError::connection)?;
        Ok(())
    }

    async fn classify_end(&mut self, client: &ObsClient, probe: Duration) -> StreamStep {
        // Hold the probe until a timeout can retire it. Dropping it first
        // records a caller cancel, and a returned GetVersion error is the
        // session-end text rather than a bare close.
        let recovery = self.recover(client);
        tokio::pin!(recovery);
        match tokio::time::timeout(probe, &mut recovery).await {
            Ok(Ok(())) => StreamStep::Lagged(UNREPORTED_SKIP),
            Ok(Err(error)) => StreamStep::Closed(Some(error)),
            Err(_) => {
                client.retire_after_deadline();
                StreamStep::Closed(None)
            }
        }
    }
}

/// One step of [`ObsEventStream::next`].
#[derive(Debug, Clone)]
pub(crate) enum StreamStep {
    /// A normalized event.
    Event(ObsEvent),
    /// The broadcast dropped `skipped` events and the subscription was replaced.
    Lagged(u64),
    /// The socket closed. `Some` is the live probe's failure.
    Closed(Option<AppError>),
}

impl PartialEq for StreamStep {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Event(left), Self::Event(right)) => left == right,
            (Self::Lagged(left), Self::Lagged(right)) => left == right,
            (Self::Closed(left), Self::Closed(right)) => {
                left.as_ref().map(ToString::to_string) == right.as_ref().map(ToString::to_string)
            }
            _ => false,
        }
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
    use crate::obs::client::EVENT_BUFFER;
    use crate::obs::testing::wire::{self, Reply};
    use serde_json::json;
    use std::time::Duration;
    use tokio::sync::oneshot;

    struct HeldBurst {
        client: ObsClient,
        events: ObsEventStream,
        release: oneshot::Sender<()>,
        finish: oneshot::Sender<()>,
        server: tokio::task::JoinHandle<()>,
    }

    /// Send `frames` meter events while the receiver is not polling.
    /// `version_rounds` counts every `GetVersion`, including connect.
    async fn hold_unread_meters(frames: usize, version_rounds: usize) -> HeldBurst {
        let (listener, port) = wire::listen().await;
        let (burst, begin_burst) = oneshot::channel();
        let (release, released) = oneshot::channel();
        let (finish, finished) = oneshot::channel();
        let server = tokio::spawn(async move {
            let mut socket = wire::accept(listener).await;
            let mut begin_burst = Some(begin_burst);
            let version = Reply::Ok(wire::version(&[]));
            let meters = wire::event("InputVolumeMeters", 65536, json!({"inputs":[]}));
            for index in 0..version_rounds {
                let request = wire::read_json(&mut socket).await;
                assert_eq!(request["d"]["requestType"], "GetVersion");
                wire::send_json(&mut socket, &wire::response(&request, &version)).await;
                if index == 0 {
                    begin_burst.take().unwrap().await.unwrap();
                    for _ in 0..frames {
                        wire::send_json(&mut socket, &meters).await;
                    }
                }
            }
            released.await.unwrap();
            wire::send_json(&mut socket, &meters).await;
            finished.await.unwrap();
        });
        let (client, events) = crate::obs::testing::connect_loopback(port).await.unwrap();
        burst.send(()).unwrap();
        client.get_version().await.unwrap();
        HeldBurst {
            client,
            events,
            release,
            finish,
            server,
        }
    }

    #[tokio::test]
    async fn broadcast_lag_recovers_after_liveness_without_disconnect() {
        let HeldBurst {
            client,
            mut events,
            release,
            finish,
            server,
        } = hold_unread_meters(EVENT_BUFFER + 1, 3).await;
        let probe = Duration::from_secs(2);
        assert!(
            matches!(
                tokio::time::timeout(probe, events.next(&client, probe))
                    .await
                    .unwrap(),
                StreamStep::Lagged(UNREPORTED_SKIP)
            ),
            "fixture must exercise actual pinned-library lag"
        );
        release.send(()).unwrap();
        assert_eq!(
            tokio::time::timeout(probe, events.next(&client, probe))
                .await
                .unwrap(),
            StreamStep::Event(ObsEvent::InputLevelsUpdated(Vec::new()))
        );
        finish.send(()).unwrap();
        server.await.unwrap();
    }

    #[tokio::test]
    async fn a_meter_stall_inside_the_buffer_stays_an_event() {
        // 256 frames overflowed the library default of 100 slots.
        let HeldBurst {
            client,
            mut events,
            release,
            finish,
            server,
        } = hold_unread_meters(256, 2).await;
        let probe = Duration::from_secs(2);
        assert_eq!(
            tokio::time::timeout(probe, events.next(&client, probe))
                .await
                .unwrap(),
            StreamStep::Event(ObsEvent::InputLevelsUpdated(Vec::new()))
        );
        release.send(()).unwrap();
        finish.send(()).unwrap();
        server.await.unwrap();
    }

    #[tokio::test]
    async fn a_probe_timeout_is_a_deadline_and_not_a_caller_cancel() {
        let HeldBurst {
            client,
            mut events,
            release,
            finish,
            server,
        } = hold_unread_meters(EVENT_BUFFER + 1, 2).await;
        let step = tokio::time::timeout(
            Duration::from_secs(2),
            events.next(&client, Duration::from_millis(50)),
        )
        .await
        .expect("probe");
        assert_eq!(step, StreamStep::Closed(None));
        assert_eq!(
            client.retirement_reason(),
            Some(crate::infra::error::ObsRetirement::Deadline)
        );
        let _ = release.send(());
        let _ = finish.send(());
        server.abort();
    }
}

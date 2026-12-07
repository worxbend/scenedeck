//! Thin async wrapper around `obws::Client`.
//!
//! Only this adapter layer imports from `obws`. External OBS types are
//! converted to domain types here or in `mapper` before returning.

use std::future::Future;
use std::sync::Arc;

use obws::Client;

use crate::domain::connection::credential::ObsPassword;
use crate::domain::connection::endpoint::{EndpointKey, ObsEndpoint};
use crate::domain::connection::id::ConnectionId;
use crate::domain::connection::tls::{ConnectionSecurity, LoadedClientCertificate};
use crate::infra::error::{AppError, ObsRetirement};
use crate::obs::event::ObsEventStream;

use super::error::from_gate;

mod control;
pub(in crate::obs) mod identity;
mod outputs;
mod screenshots;

#[cfg(test)]
pub(crate) use screenshots::png_data_uri;
mod session_reads;
mod snapshot;
mod source_detail;
mod stats;

/// Slots in the OBS event broadcast.
///
/// Meter frames arrive about twenty times a second. The library default of
/// 100 slots is about five seconds, and a stall of 256 frames overflowed it.
/// 1024 slots are about fifty seconds of that stream.
pub(super) const EVENT_BUFFER: usize = 1024;

/// Cheaply cloneable handle to an active OBS WebSocket session.
#[derive(Clone)]
pub(crate) struct ObsClient {
    pub(super) inner: Arc<Client>,
    requests: Arc<super::requests::RequestGate>,
    images: Arc<super::requests::RequestGate>,
    endpoint: EndpointKey,
    connection_id: ConnectionId,
    observation: Arc<std::sync::atomic::AtomicU64>,
    video_settings: Arc<stats::VideoSettingsCache>,
}

impl ObsClient {
    /// Connect to OBS for the saved connection `connection_id`, returning the
    /// client and an owned event stream.
    ///
    /// The subscription adds `INPUT_VOLUME_METERS` to the usual set. That is a
    /// high-volume event — OBS pushes every active input's levels about twenty
    /// times a second — and it is the only source of the mixer volume meters,
    /// so it has to be asked for at connect time.
    pub(crate) async fn connect(
        endpoint: &ObsEndpoint,
        connection_id: ConnectionId,
        password: Option<&ObsPassword>,
        security: &ConnectionSecurity,
        client_certificate: Option<&LoadedClientCertificate>,
    ) -> Result<(Self, ObsEventStream), AppError> {
        let client = super::connect::open(endpoint, password, security, client_certificate).await?;

        let events = client.events().map_err(AppError::connection)?;

        Ok((
            Self {
                inner: Arc::new(client),
                requests: Arc::new(super::requests::RequestGate::default()),
                images: Arc::new(super::requests::RequestGate::optional_image()),
                endpoint: endpoint.key(),
                connection_id,
                observation: Arc::new(std::sync::atomic::AtomicU64::new(0)),
                video_settings: Arc::new(stats::VideoSettingsCache::new()),
            },
            // Wrapped here so the raw `obws` stream never leaves this module.
            ObsEventStream::new(events),
        ))
    }

    /// Whether two handles share the same WebSocket connection, including across reconnects to one endpoint.
    pub(crate) fn same_connection(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }

    /// Fence this connection before cancelling its tasks. Existing uncertain
    /// requests are not retried; drop all handles to release the socket.
    pub(crate) fn retire(&self) {
        self.requests.retire();
        self.images.retire();
    }

    /// Close ordinary admission synchronously, without dropping admitted work.
    pub(crate) fn begin_disconnect(&self) {
        self.requests.close();
        self.images.close();
    }

    /// Drain admitted controls, then issue one private shutdown handle. The
    /// closed ordinary lane can never be reopened or used to replay commands.
    ///
    /// Image admission is left alone. A screenshot has no deadline, and waiting
    /// for it spends the disconnect budget before StopStream can run.
    pub(crate) async fn disconnect_client(&self) -> Result<Self, AppError> {
        self.requests
            .drain_for_shutdown()
            .await
            .map_err(|error| from_gate("disconnect", error))?;
        Ok(Self {
            requests: Arc::new(super::requests::RequestGate::shutdown()),
            ..self.clone()
        })
    }

    pub(crate) fn retire_after_deadline(&self) {
        self.requests
            .retire_with_reason(super::requests::RetirementReason::Deadline);
    }

    pub(crate) fn retirement_reason(&self) -> Option<ObsRetirement> {
        self.requests.retirement_reason()
    }

    /// Complete when cancellation or a response deadline retires this socket's
    /// admission. The session owner must then stop its tasks and drop handles.
    pub(crate) async fn wait_retired(&self) {
        self.requests.wait_retired().await;
    }

    pub(super) async fn request<T>(
        &self,
        request: impl Future<Output = obws::error::Result<T>>,
    ) -> Result<T, super::requests::GateError> {
        self.requests.run(request).await
    }

    /// A write. It waits until every earlier write on this socket has a
    /// reply, then checks `valid` immediately before the first poll.
    pub(super) async fn mutation<T>(
        &self,
        valid: &(impl Fn() -> bool + Sync),
        request: impl Future<Output = obws::error::Result<T>>,
    ) -> Result<T, super::requests::GateError> {
        self.requests.run_mutation(request, valid).await
    }

    #[cfg(test)]
    pub(super) fn waiting_writes(&self) -> usize {
        self.requests.waiting_writes()
    }

    pub(crate) fn next_observation(&self) -> u64 {
        self.observation
            .fetch_add(1, std::sync::atomic::Ordering::AcqRel)
            + 1
    }

    pub(crate) fn endpoint(&self) -> &str {
        self.endpoint.as_str()
    }
}

fn thumbnail_dimensions(width: u32, height: u32) -> (u32, u32) {
    let width = width.max(1);
    let height = height.max(1);
    let scale = (f64::from(screenshots::MAX_THUMBNAIL_WIDTH) / f64::from(width))
        .min(f64::from(screenshots::MAX_THUMBNAIL_HEIGHT) / f64::from(height))
        .min(1.0);
    (
        (f64::from(width) * scale).round().max(1.0) as u32,
        (f64::from(height) * scale).round().max(1.0) as u32,
    )
}

pub(in crate::obs) fn text_is_file_backed(
    settings: &serde_json::Value,
    defaults: &serde_json::Value,
) -> bool {
    ["read_from_file", "from_file"].iter().any(|key| {
        settings
            .get(*key)
            .or_else(|| defaults.get(*key))
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false)
    })
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod command_wire_tests;
#[cfg(test)]
mod control_tests;

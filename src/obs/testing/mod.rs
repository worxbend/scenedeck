//! Loopback OBS WebSocket servers shared by protocol and controller tests.

pub(crate) mod client_ext;
pub(crate) mod scripted;
pub(crate) mod stateful;
pub(crate) mod wire;

use crate::domain::connection::id::ConnectionId;
use crate::domain::connection::tls::ConnectionSecurity;
use crate::domain::test_support::endpoint;
use crate::infra::error::AppError;
use crate::obs::client::ObsClient;
use crate::obs::event::ObsEventStream;

/// The saved connection every loopback client is opened for.
pub(crate) fn loopback_connection() -> ConnectionId {
    ConnectionId::from("loopback")
}

/// Connect the real client to the mock OBS listening on loopback `port`.
pub(crate) async fn connect_loopback(port: u16) -> Result<(ObsClient, ObsEventStream), AppError> {
    ObsClient::connect(
        &endpoint::loopback(port),
        loopback_connection(),
        None,
        &ConnectionSecurity::default(),
        None,
    )
    .await
}

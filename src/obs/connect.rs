//! Open an OBS WebSocket and classify a connect failure.
//!
//! Close code 4009 is a rejected password. Every other failure stays a
//! connection error, so a refused command never looks like a disconnect
//! and a down host never looks like a bad password.

use std::time::Duration;

use obws::client::ConnectConfig;
use obws::requests::EventSubscription;
use obws::Client;

use crate::domain::connection::credential::ObsPassword;
use crate::domain::connection::endpoint::ObsEndpoint;
use crate::domain::connection::tls::{ConnectionSecurity, LoadedClientCertificate};
use crate::infra::error::AppError;

use super::client::EVENT_BUFFER;

mod pinned;
mod tunnel;

#[cfg(test)]
mod tests;

/// How long the socket and the handshake may take together.
///
/// `obws` applies `connect_timeout` only to the socket. The wrapper is the
/// handshake deadline, and it uses this same budget. A longer socket timer
/// would never fire.
const CONNECT_BUDGET: Duration = Duration::from_secs(15);

/// Open the socket and finish the handshake, or stop at [`CONNECT_BUDGET`].
///
/// `tls: false` dials `ws://` and ignores pins and the client certificate.
/// `tls: true` with no pins and no certificate file uses `obws` `wss://`.
/// Pins or a client certificate dial TLS first, then hand `obws` a loopback
/// `ws://` that carries those bytes. The OBS password handshake still runs.
pub(super) async fn open(
    endpoint: &ObsEndpoint,
    password: Option<&ObsPassword>,
    security: &ConnectionSecurity,
    client_certificate: Option<&LoadedClientCertificate>,
) -> Result<Client, AppError> {
    if !security.tls {
        return handshake(endpoint, password, false).await;
    }
    if security.relay_fingerprints.is_empty() && security.client_certificate_file.is_empty() {
        return handshake(endpoint, password, true).await;
    }
    let config = pinned::client_config(security, client_certificate)?;
    tunnel::open(endpoint, password, config).await
}

pub(super) async fn handshake(
    endpoint: &ObsEndpoint,
    password: Option<&ObsPassword>,
    tls: bool,
) -> Result<Client, AppError> {
    tokio::time::timeout(
        CONNECT_BUDGET,
        Client::connect_with_config(ConnectConfig {
            host: endpoint.host().to_string(),
            port: endpoint.port().get(),
            password: password.map(ObsPassword::expose),
            event_subscriptions: Some(
                EventSubscription::ALL | EventSubscription::INPUT_VOLUME_METERS,
            ),
            broadcast_capacity: EVENT_BUFFER,
            connect_timeout: CONNECT_BUDGET,
            dangerous: None,
            tls,
        }),
    )
    .await
    .map_err(AppError::connection)?
    .map_err(failure)
}

/// Map one `obws` connect error. The deadline around [`open`] is not an
/// `obws` error; [`open`] reports that elapsed wait itself. Private so the
/// `obws` error type stays inside this module.
fn failure(error: obws::error::Error) -> AppError {
    if let obws::error::Error::Handshake(obws::client::HandshakeError::ConnectionClosed(Some(
        details,
    ))) = &error
    {
        if u16::from(details.code)
            == u16::from(obws::responses::WebSocketCloseCode::AuthenticationFailed)
        {
            return AppError::auth(details.reason.clone());
        }
    }
    AppError::connection(error)
}

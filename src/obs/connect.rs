//! Classify an OBS WebSocket connect failure.
//!
//! Close code 4009 is a rejected password. Every other failure stays a
//! connection error, so a refused command never looks like a disconnect
//! and a down host never looks like a bad password.

use crate::infra::error::AppError;

/// Map one `obws` connect error. The timeout around the connect is not an
/// `obws` error and stays [`AppError::connection`] at the call site.
pub(crate) fn failure(error: obws::error::Error) -> AppError {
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

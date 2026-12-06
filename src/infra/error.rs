//! Error type shared across OBS, storage, and controller boundaries.
//!
//! `StorageError` lives here, not under `storage`, because `AppError` wraps
//! it and `infra` cannot import another application module. The store file
//! and the failure kind are in [`storage`].

use std::sync::Arc;

use thiserror::Error;

mod obs;
mod storage;

pub(crate) use obs::{ObsErrorKind, ObsRequestError, ObsRetirement};
pub(crate) use storage::{
    ShowCurationLoadError, StorageError, StorageErrorKind, StoreFile, StoreRule,
};

/// Application-level error normalized for controller/UI handling.
///
/// Sources that are not `Clone` are held in `Arc`, because `AppEvent` clones
/// this value onto the GTK thread.
#[derive(Debug, Error, Clone)]
pub enum AppError {
    /// OBS WebSocket connection setup failed.
    #[error("OBS connection failed: {0}")]
    Connection(String),

    /// OBS closed the handshake because the password was rejected.
    #[error("OBS authentication failed: {0}")]
    Auth(String),

    /// OBS accepted the connection but a request failed.
    #[error("OBS request failed: {0}")]
    Request(String),

    /// OBS accepted the connection but one request failed, and the cause
    /// chain is still attached.
    #[error("OBS request failed: {0}")]
    Obs(#[source] ObsRequestError),

    /// Local file storage failed.
    #[error("Storage error: {0}")]
    Storage(StorageError),

    /// The Secret Service keyring failed. A missing saved password stays
    /// `Ok(None)` on read; [`CredentialError::NotFound`] is for a caller that
    /// treats absence as the failure.
    #[error("Credential error: {0}")]
    Credential(CredentialError),
}

/// Secret Service failure. `NoEntry` on a password read stays `Ok(None)`;
/// [`NotFound`](Self::NotFound) is for a caller that treats absence as failure.
#[derive(Debug, Error, Clone)]
pub enum CredentialError {
    /// The keyring is locked, or the platform refused access to it.
    #[error("the credential store is locked: {0}")]
    Locked(Arc<str>),

    /// The platform secure store failed at runtime.
    #[error("the credential store is unavailable: {0}")]
    Unavailable(Arc<str>),

    /// The caller required a credential and the store has none.
    #[error("no credential is stored")]
    NotFound,

    /// The keyring rejected the entry for any other reason.
    #[error("{0}")]
    Backend(Arc<str>),
}

impl AppError {
    /// Normalize an upstream connection error.
    pub fn connection(error: impl std::fmt::Display) -> Self {
        Self::Connection(error.to_string())
    }

    /// OBS rejected the password during the WebSocket handshake.
    pub fn auth(detail: impl Into<String>) -> Self {
        Self::Auth(detail.into())
    }

    /// Normalize an upstream OBS request error.
    pub fn request(error: impl std::fmt::Display) -> Self {
        Self::Request(error.to_string())
    }

    /// Normalize a local file-storage error.
    pub fn storage(error: impl Into<StorageError>) -> Self {
        Self::Storage(error.into())
    }

    /// Normalize a Secret Service failure.
    pub fn credential(error: CredentialError) -> Self {
        Self::Credential(error)
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;

    #[test]
    fn constructors_preserve_display_text() {
        assert_eq!(
            AppError::connection("refused").to_string(),
            "OBS connection failed: refused"
        );
        assert_eq!(
            AppError::auth("rejected").to_string(),
            "OBS authentication failed: rejected"
        );
        assert_eq!(
            AppError::request("missing scene").to_string(),
            "OBS request failed: missing scene"
        );
        assert_eq!(
            AppError::storage(StorageError::io(
                StoreFile::Config,
                io::Error::other("disk full"),
            ))
            .to_string(),
            "Storage error: disk full"
        );
        assert_eq!(
            AppError::credential(CredentialError::NotFound).to_string(),
            "Credential error: no credential is stored"
        );
    }
}

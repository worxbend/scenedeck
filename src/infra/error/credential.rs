//! Secret Service failure.
//!
//! `NoEntry` on a password read stays `Ok(None)`. [`CredentialError::NotFound`]
//! is for a caller that treats absence as the failure. An empty connection
//! identity is [`CredentialError::InvalidIdentity`], not a keyring rejection.

use std::sync::Arc;

use thiserror::Error;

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

    /// The connection identity has no text, so it cannot name a keyring entry.
    ///
    /// The sentence is the one an empty identity already produced.
    #[error("connection identity is empty")]
    InvalidIdentity,

    /// The keyring rejected the entry for any other reason.
    #[error("{0}")]
    Backend(Arc<str>),
}

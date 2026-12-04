//! OBS WebSocket password storage via the Linux Secret Service (D-Bus keyring).
//!
//! Passwords are stored in the system keyring (GNOME Keyring / KWallet), never
//! in `config.json`. Entries are keyed by app ID and immutable connection ID.
//! The migrated default connection retains the original username.
//!
//! Items are found by their `service` and `username` attributes in every
//! collection. Items saved by keyring 3 also carry `target` and
//! `application`; the extra attributes do not stop the search matching them.

use std::sync::Arc;

use dbus_secret_service_keyring_store::Store;
use keyring_core::{CredentialStore as KeyringStore, Entry, Error as KeyringError};

use crate::app_info::APP_ID;
use crate::domain::connection::credential::{CredentialStore, ObsPassword};
use crate::domain::connection::id::ConnectionId;
use crate::infra::error::{AppError, CredentialError};

const SECRET_USER: &str = "obs-websocket";

fn secret_user(connection_id: &ConnectionId) -> Result<String, AppError> {
    if connection_id.as_str().is_empty() {
        return Err(AppError::credential(CredentialError::Backend(Arc::from(
            "connection identity is empty",
        ))));
    }
    Ok(if connection_id.is_legacy_default() {
        SECRET_USER.to_string()
    } else {
        format!("{SECRET_USER}:{}", connection_id.as_str())
    })
}

fn classify_keyring(error: KeyringError) -> CredentialError {
    match error {
        KeyringError::NoStorageAccess(source) => {
            CredentialError::Locked(Arc::from(source.to_string()))
        }
        KeyringError::PlatformFailure(source) => {
            CredentialError::Unavailable(Arc::from(source.to_string()))
        }
        KeyringError::NoEntry => CredentialError::NotFound,
        other => CredentialError::Backend(Arc::from(other.to_string())),
    }
}

/// Opens a Secret Service session for one operation.
///
/// A store per call, not one per process: a session bus or keyring daemon
/// that is missing at the first call can appear later, and a cached failure
/// would last until restart.
fn entry(connection_id: &ConnectionId) -> Result<Entry, AppError> {
    let user = secret_user(connection_id)?;
    let store: Arc<KeyringStore> =
        Store::new().map_err(|error| AppError::credential(classify_keyring(error)))?;
    Entry::new_in_store(&store, APP_ID, &user)
        .map_err(|error| AppError::credential(classify_keyring(error)))
}

/// The production [`CredentialStore`]: the Linux Secret Service.
pub struct KeyringCredentialStore;

impl CredentialStore for KeyringCredentialStore {
    fn read(&self, connection_id: &ConnectionId) -> Result<Option<ObsPassword>, AppError> {
        match entry(connection_id)?.get_password() {
            Ok(password) => Ok(Some(ObsPassword::from(password))),
            Err(KeyringError::NoEntry) => Ok(None),
            Err(error) => Err(AppError::credential(classify_keyring(error))),
        }
    }

    fn write(&self, connection_id: &ConnectionId, password: &ObsPassword) -> Result<(), AppError> {
        entry(connection_id)?
            .set_password(password.expose())
            .map_err(|error| AppError::credential(classify_keyring(error)))
    }

    fn delete(&self, connection_id: &ConnectionId) -> Result<(), AppError> {
        match entry(connection_id)?.delete_credential() {
            Ok(()) | Err(KeyringError::NoEntry) => Ok(()),
            Err(error) => Err(AppError::credential(classify_keyring(error))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connection_credentials_have_distinct_keys_without_legacy_fallback() {
        assert_eq!(secret_user(&"default".into()).unwrap(), "obs-websocket");
        assert_eq!(
            secret_user(&"studio".into()).unwrap(),
            "obs-websocket:studio"
        );
        assert_ne!(
            secret_user(&"studio".into()).unwrap(),
            secret_user(&"event".into()).unwrap()
        );
        assert_ne!(
            secret_user(&"obs-websocket".into()).unwrap(),
            secret_user(&"default".into()).unwrap()
        );
        assert!(matches!(
            secret_user(&"".into()),
            Err(AppError::Credential(CredentialError::Backend(_)))
        ));
    }

    #[test]
    fn keyring_failures_keep_their_kind() {
        let locked = classify_keyring(KeyringError::NoStorageAccess(Box::new(
            std::io::Error::other("locked"),
        )));
        let unavailable = classify_keyring(KeyringError::PlatformFailure(Box::new(
            std::io::Error::other("dbus"),
        )));
        let missing = classify_keyring(KeyringError::NoEntry);
        let rejected = classify_keyring(KeyringError::TooLong("user".into(), 8));

        assert!(matches!(locked, CredentialError::Locked(detail) if detail.contains("locked")));
        assert!(matches!(
            unavailable,
            CredentialError::Unavailable(detail) if detail.contains("dbus")
        ));
        assert!(matches!(missing, CredentialError::NotFound));
        assert!(matches!(rejected, CredentialError::Backend(_)));
    }
}

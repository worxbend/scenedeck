//! The OBS WebSocket password as a value that does not print itself, and the
//! one port through which it is stored.

use std::fmt;

use super::id::ConnectionId;
use crate::infra::error::CredentialError;

/// Which store currently holds this connection's password.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CredentialHome {
    /// GNOME Keyring, KWallet, or another `org.freedesktop.secrets` service.
    SecretService,
    /// A private unencrypted file. Used only when no secret service can run.
    LocalFile,
}

/// Where each saved connection's OBS password is kept, keyed by its
/// immutable connection ID.
///
/// The controller reads through it at connect time and the Settings
/// connection editor reads and writes through it, so both see the same
/// store. Calls block on D-Bus or the local file: make them only from
/// Tokio's blocking pool or the Secret lane, never from the GTK thread or
/// an async task.
///
/// A failure is a [`CredentialError`]: a keyring kind, or an identity that
/// cannot name an entry. It is not an OBS failure. A missing password is
/// `Ok(None)`, including when no secret service is running.
pub(crate) trait CredentialStore: Send + Sync {
    /// The stored password, or `None` when the connection has none.
    fn read(&self, connection_id: &ConnectionId) -> Result<Option<ObsPassword>, CredentialError>;

    /// Store `password`, replacing any earlier one.
    fn write(
        &self,
        connection_id: &ConnectionId,
        password: &ObsPassword,
    ) -> Result<(), CredentialError>;

    /// Remove the stored password. Removing one that does not exist succeeds.
    fn delete(&self, connection_id: &ConnectionId) -> Result<(), CredentialError>;

    /// [`read`](Self::read) plus the store the password came from.
    ///
    /// The default reports the secret service. The production store overrides
    /// it when the password is in the local file.
    fn read_with_home(
        &self,
        connection_id: &ConnectionId,
    ) -> Result<(Option<ObsPassword>, CredentialHome), CredentialError> {
        self.read(connection_id)
            .map(|password| (password, CredentialHome::SecretService))
    }

    /// [`write`](Self::write) plus the store that kept the password.
    fn write_with_home(
        &self,
        connection_id: &ConnectionId,
        password: &ObsPassword,
    ) -> Result<CredentialHome, CredentialError> {
        self.write(connection_id, password)
            .map(|()| CredentialHome::SecretService)
    }

    /// [`delete`](Self::delete) plus the store later saves will use.
    fn delete_with_home(
        &self,
        connection_id: &ConnectionId,
    ) -> Result<CredentialHome, CredentialError> {
        self.delete(connection_id)
            .map(|()| CredentialHome::SecretService)
    }
}

/// An OBS WebSocket password.
///
/// `Debug` prints a placeholder and there is no `Display`, so a password held
/// in a logged or panicking structure cannot leak through formatting. Read
/// the text with [`ObsPassword::expose`] only where it must leave as text:
/// the keyring, the OBS handshake and the Settings password field.
///
/// The text is not zeroed on drop. `obws` copies it into its own `String` at
/// connect time, so zeroing this copy alone would not clear the password from
/// memory.
#[derive(Clone)]
pub(crate) struct ObsPassword(Box<str>);

impl ObsPassword {
    pub(crate) fn expose(&self) -> &str {
        &self.0
    }
}

impl From<String> for ObsPassword {
    fn from(password: String) -> Self {
        Self(password.into_boxed_str())
    }
}

impl From<&str> for ObsPassword {
    fn from(password: &str) -> Self {
        Self(password.into())
    }
}

impl fmt::Debug for ObsPassword {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ObsPassword(***)")
    }
}

#[cfg(test)]
mod tests {
    use super::ObsPassword;

    #[test]
    fn debug_prints_a_placeholder_instead_of_the_password() {
        let password = ObsPassword::from("hunter2-fixture");

        assert_eq!(format!("{password:?}"), "ObsPassword(***)");
        assert_eq!(format!("{:?}", Some(password)), "Some(ObsPassword(***))");
    }

    #[test]
    fn expose_returns_the_exact_text() {
        assert_eq!(ObsPassword::from(" spaced ").expose(), " spaced ");
        assert_eq!(ObsPassword::from(String::from("zażółć")).expose(), "zażółć");
    }
}

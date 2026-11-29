//! The immutable identity of a saved OBS connection.

use serde::{Deserialize, Serialize};

/// Which saved connection a credential, a show workspace or a live session
/// belongs to. The connection's display name may change; this never does.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct ConnectionId(String);

impl ConnectionId {
    /// The identity the setup from before saved connections migrated to.
    /// Its keyring entry keeps the original username, and only it may adopt
    /// the legacy registry.
    const LEGACY_DEFAULT: &'static str = "default";

    pub(crate) fn legacy_default() -> Self {
        Self(Self::LEGACY_DEFAULT.to_owned())
    }

    pub(crate) fn is_legacy_default(&self) -> bool {
        self.0 == Self::LEGACY_DEFAULT
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<String> for ConnectionId {
    fn from(id: String) -> Self {
        Self(id)
    }
}

impl From<&str> for ConnectionId {
    fn from(id: &str) -> Self {
        Self(id.to_owned())
    }
}

impl From<ConnectionId> for String {
    fn from(id: ConnectionId) -> Self {
        id.0
    }
}

#[cfg(test)]
mod tests {
    use super::ConnectionId;

    #[test]
    fn only_the_migrated_setup_is_the_legacy_default() {
        assert!(ConnectionId::legacy_default().is_legacy_default());
        for id in ["Default", "default ", "", "3f2a-guest"] {
            assert!(!ConnectionId::from(id).is_legacy_default(), "{id:?}");
        }
    }

    #[test]
    fn serializes_as_the_bare_id_string() {
        let id = ConnectionId::from("guest-id");
        assert_eq!(serde_json::to_string(&id).unwrap(), r#""guest-id""#);
        assert_eq!(
            serde_json::from_str::<ConnectionId>(r#""default""#).unwrap(),
            ConnectionId::legacy_default()
        );
    }
}

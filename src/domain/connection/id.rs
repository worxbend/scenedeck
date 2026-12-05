//! The immutable identity of a saved OBS connection, and the rule every list
//! of saved connections keeps.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use super::endpoint::EndpointError;

/// Which saved connection a credential, a show workspace or a live session
/// belongs to. The connection's display name may change; this never does.
///
/// New identities come only from [`ConnectionId::parse`]. Reading a saved
/// file stays lenient: serde accepts any string, and
/// [`check_profiles`] refuses an empty one in the saved connection list.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct ConnectionId(String);

/// Why text is not a new connection identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConnectionIdError {
    /// Empty, or only whitespace. The keyring keys each password by the
    /// identity, so a blank one could be shared by unrelated connections.
    Blank,
}

impl ConnectionId {
    /// The identity the setup from before saved connections migrated to.
    /// Its keyring entry keeps the original username, and only it may adopt
    /// the legacy registry.
    const LEGACY_DEFAULT: &'static str = "default";

    /// A new identity, exactly as given. Refuses blank text.
    pub(crate) fn parse(text: &str) -> Result<Self, ConnectionIdError> {
        if text.trim().is_empty() {
            return Err(ConnectionIdError::Blank);
        }
        Ok(Self(text.to_owned()))
    }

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

/// Test fixtures name identities as literals, blank ones included, to build
/// the shapes a hand-edited file can hold.
#[cfg(test)]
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

/// Why a saved connection list refuses a profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ProfileError {
    /// The identity is empty, so its password could not be told apart.
    EmptyId,
    /// The display name is empty or only whitespace, so the connection
    /// picker would show nothing to choose.
    BlankName,
    /// Another saved connection already holds this identity, so the two
    /// would share one password.
    DuplicateId,
    /// The stored host and port are not an OBS endpoint.
    InvalidEndpoint(EndpointError),
}

/// Refuses a display name the connection picker could not show.
pub(crate) fn check_profile_name(name: &str) -> Result<(), ProfileError> {
    if name.trim().is_empty() {
        return Err(ProfileError::BlankName);
    }
    Ok(())
}

/// Refuses one saved connection whose identity or name breaks the list rule.
///
/// Only an empty identity is refused here, not a whitespace one: saved files
/// holding such an identity load today, and [`ConnectionId::parse`] keeps new
/// ones from being minted.
pub(crate) fn check_profile(id: &ConnectionId, name: &str) -> Result<(), ProfileError> {
    if id.as_str().is_empty() {
        return Err(ProfileError::EmptyId);
    }
    check_profile_name(name)
}

/// Refuses a saved connection list in which any profile breaks
/// [`check_profile`] or two profiles share an identity.
pub(crate) fn check_profiles<'a>(
    profiles: impl IntoIterator<Item = (&'a ConnectionId, &'a str)>,
) -> Result<(), ProfileError> {
    let mut ids = HashSet::new();
    for (id, name) in profiles {
        check_profile(id, name)?;
        if !ids.insert(id) {
            return Err(ProfileError::DuplicateId);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        check_profile, check_profile_name, check_profiles, ConnectionId, ConnectionIdError,
        ProfileError,
    };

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

    #[test]
    fn parse_refuses_blank_text_and_keeps_any_other_text_exactly() {
        for blank in ["", " ", "\t\n", "\u{3000}"] {
            assert_eq!(
                ConnectionId::parse(blank),
                Err(ConnectionIdError::Blank),
                "{blank:?}"
            );
        }
        for text in ["default", " padded ", "3f2a-guest", "zażółć"] {
            assert_eq!(ConnectionId::parse(text).unwrap().as_str(), text);
        }
        assert!(ConnectionId::parse("default").unwrap().is_legacy_default());
    }

    #[test]
    fn a_profile_needs_an_identity_and_a_name_with_text() {
        let id = ConnectionId::from("guest-id");
        assert_eq!(check_profile(&id, "Event laptop"), Ok(()));
        assert_eq!(check_profile(&id, " "), Err(ProfileError::BlankName));
        assert_eq!(check_profile_name(""), Err(ProfileError::BlankName));
        assert_eq!(
            check_profile(&ConnectionId::from(""), "OBS"),
            Err(ProfileError::EmptyId)
        );
        assert_eq!(
            check_profile(&ConnectionId::from(" "), "OBS"),
            Ok(()),
            "saved files with a whitespace identity still load"
        );
    }

    #[test]
    fn a_profile_list_refuses_a_shared_identity() {
        let [first, second] = [ConnectionId::from("a"), ConnectionId::from("b")];
        assert_eq!(check_profiles([(&first, "A"), (&second, "B")]), Ok(()));
        assert_eq!(check_profiles([]), Ok(()));
        assert_eq!(
            check_profiles([(&first, "A"), (&first, "Again")]),
            Err(ProfileError::DuplicateId)
        );
        assert_eq!(
            check_profiles([(&first, "A"), (&second, "")]),
            Err(ProfileError::BlankName)
        );
    }
}

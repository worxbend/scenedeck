//! How SceneDeck names an OBS scene, input or source, and the one rule for
//! finding the object a stored reference means.

use serde::{Deserialize, Serialize};
use std::ops::Deref;

/// OBS reports the nil UUID for an object whose identity it does not know.
const NIL_UUID: &str = "00000000-0000-0000-0000-000000000000";

/// Declares the name OBS addresses one kind of object by. The type keeps a
/// scene name from standing in for an input name, while it reads, compares,
/// hashes and serializes exactly as the plain string OBS sends. A bounded
/// context declares its own names with it, so its paths are absolute.
macro_rules! obs_name {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(
            Debug,
            Clone,
            Default,
            PartialEq,
            Eq,
            PartialOrd,
            Ord,
            Hash,
            ::serde::Serialize,
            ::serde::Deserialize,
        )]
        #[serde(transparent)]
        pub(crate) struct $name(String);

        impl $name {
            pub(crate) fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl From<String> for $name {
            fn from(name: String) -> Self {
                Self(name)
            }
        }

        impl From<&str> for $name {
            fn from(name: &str) -> Self {
                Self(name.to_owned())
            }
        }

        impl From<$name> for String {
            fn from(name: $name) -> Self {
                name.0
            }
        }

        impl ::std::ops::Deref for $name {
            type Target = str;

            fn deref(&self) -> &str {
                &self.0
            }
        }

        /// Lets maps keyed by this name be queried with a `&str`.
        impl ::std::borrow::Borrow<str> for $name {
            fn borrow(&self) -> &str {
                &self.0
            }
        }

        impl PartialEq<str> for $name {
            fn eq(&self, other: &str) -> bool {
                self.0 == other
            }
        }

        impl PartialEq<String> for $name {
            fn eq(&self, other: &String) -> bool {
                self.0 == *other
            }
        }

        impl PartialEq<&str> for $name {
            fn eq(&self, other: &&str) -> bool {
                self.0 == *other
            }
        }

        impl ::std::fmt::Display for $name {
            fn fmt(&self, formatter: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                formatter.write_str(&self.0)
            }
        }
    };
}
pub(crate) use obs_name;

obs_name!(
    /// The name of an OBS scene, `sceneName` in the protocol. OBS keeps it
    /// unique within a scene collection, and the user can rename it.
    SceneName
);

obs_name!(
    /// The name of an OBS input, `inputName` in the protocol. OBS keeps it
    /// unique within a scene collection, and the user can rename it.
    InputName
);

/// A UUID that OBS assigned to an object. Never empty and never nil.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub(crate) struct ObsUuid(String);

impl ObsUuid {
    /// `None` when `value` carries no identity: empty, or the nil UUID.
    pub(crate) fn parse(value: impl Into<String>) -> Option<Self> {
        let value = value.into();
        (!value.is_empty() && value != NIL_UUID).then_some(Self(value))
    }
}

impl TryFrom<String> for ObsUuid {
    type Error = &'static str;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(value).ok_or("an OBS uuid must be neither empty nor nil")
    }
}

impl From<ObsUuid> for String {
    fn from(uuid: ObsUuid) -> Self {
        uuid.0
    }
}

impl Deref for ObsUuid {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

/// A reference to an OBS object: its name, plus its UUID when OBS reported one.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(crate) struct ObsRef<N> {
    pub(crate) name: N,
    pub(crate) uuid: Option<ObsUuid>,
}

impl<N: AsRef<str>> ObsRef<N> {
    /// A known UUID never falls back to a reused name. New identity information
    /// also retires an old name-only reference until it is selected again.
    pub(crate) fn matches(&self, name: &str, uuid: Option<&str>) -> bool {
        match (&self.uuid, uuid) {
            (Some(expected), Some(actual)) => **expected == *actual,
            (None, None) => self.name.as_ref() == name,
            _ => false,
        }
    }

    /// Two references collide when they share a name or an identity.
    fn collides_with(&self, other: &Self) -> bool {
        self.name.as_ref() == other.name.as_ref()
            || self.matches(other.name.as_ref(), other.uuid.as_deref())
    }
}

impl ObsRef<String> {
    /// A reference to an object OBS reports now: its current name, and its
    /// uuid when OBS reported one.
    pub(crate) fn from_observed(object: &impl ObsIdentified) -> Self {
        Self {
            name: object.obs_name().to_owned(),
            uuid: object.obs_uuid().cloned(),
        }
    }
}

/// What an operator action points at: a scene or an input, with a name
/// fallback for older servers.
pub(crate) type ActionTarget = ObsRef<String>;

/// A reference to an OBS scene. Its name is still a plain `String`, so the
/// compiler does not yet tell it apart from an [`InputRef`].
pub(crate) type SceneRef = ObsRef<String>;

/// A reference to an OBS input. Its name is still a plain `String`, so the
/// compiler does not yet tell it apart from a [`SceneRef`].
pub(crate) type InputRef = ObsRef<String>;

/// An observed OBS object that a reference can resolve to.
pub(crate) trait ObsIdentified {
    fn obs_name(&self) -> &str;
    fn obs_uuid(&self) -> Option<&ObsUuid>;
}

impl<N: AsRef<str>> ObsIdentified for ObsRef<N> {
    fn obs_name(&self) -> &str {
        self.name.as_ref()
    }

    fn obs_uuid(&self) -> Option<&ObsUuid> {
        self.uuid.as_ref()
    }
}

/// What a reference means against the objects OBS currently reports.
#[derive(Debug)]
pub(crate) enum Resolution<'a, T> {
    Unique(&'a T),
    Missing,
    /// More than one object matches the identity, or the matching object
    /// shares its name with another one.
    Ambiguous,
}

impl<'a, T> Resolution<'a, T> {
    /// The resolved object, when there is exactly one.
    pub(crate) fn unique(self) -> Option<&'a T> {
        match self {
            Self::Unique(item) => Some(item),
            Self::Missing | Self::Ambiguous => None,
        }
    }
}

/// Resolve only an unambiguous identity, never a known UUID by cached name.
pub(crate) fn resolve<'a, T, N>(items: &'a [T], target: &ObsRef<N>) -> Resolution<'a, T>
where
    T: ObsIdentified,
    N: AsRef<str>,
{
    let mut matches = items
        .iter()
        .filter(|item| target.matches(item.obs_name(), item.obs_uuid().map(|uuid| &**uuid)));
    let Some(found) = matches.next() else {
        return Resolution::Missing;
    };
    let name_is_unique = items
        .iter()
        .filter(|other| other.obs_name() == found.obs_name())
        .count()
        == 1;
    if matches.next().is_some() || !name_is_unique {
        return Resolution::Ambiguous;
    }
    Resolution::Unique(found)
}

/// Whether no two references in one configured set name the same object, by
/// name or by identity. Unlike [`resolve`], this reads no observation.
pub(crate) fn targets_distinct<N: AsRef<str>>(targets: &[&ObsRef<N>]) -> bool {
    targets.iter().enumerate().all(|(index, target)| {
        targets[index + 1..]
            .iter()
            .all(|later| !target.collides_with(later))
    })
}

#[cfg(test)]
mod tests;

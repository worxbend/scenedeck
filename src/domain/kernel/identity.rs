//! How SceneDeck names an OBS scene, input or source, and the one rule for
//! finding the object a stored reference means.

use serde::{Deserialize, Serialize};
use std::borrow::Borrow;
use std::fmt;
use std::ops::Deref;

/// OBS reports the nil UUID for an object whose identity it does not know.
const NIL_UUID: &str = "00000000-0000-0000-0000-000000000000";

/// Declares the name OBS addresses one kind of object by. The type keeps a
/// scene name from standing in for an input name, while it reads, compares,
/// hashes and serializes exactly as the plain string OBS sends.
macro_rules! obs_name {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(
            Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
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

        impl Deref for $name {
            type Target = str;

            fn deref(&self) -> &str {
                &self.0
            }
        }

        /// Lets maps keyed by this name be queried with a `&str`.
        impl Borrow<str> for $name {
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

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(&self.0)
            }
        }
    };
}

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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
    fn obs_uuid(&self) -> Option<&str>;
}

impl<N: AsRef<str>> ObsIdentified for ObsRef<N> {
    fn obs_name(&self) -> &str {
        self.name.as_ref()
    }

    fn obs_uuid(&self) -> Option<&str> {
        self.uuid.as_deref()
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
        .filter(|item| target.matches(item.obs_name(), item.obs_uuid()));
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
mod tests {
    use super::*;

    fn reference(name: &str, uuid: Option<&str>) -> ObsRef<String> {
        ObsRef {
            name: name.into(),
            uuid: uuid.and_then(ObsUuid::parse),
        }
    }

    #[test]
    fn a_name_is_stored_as_the_plain_string_and_keys_maps_by_str() {
        let scene = SceneName::from("Main");
        assert_eq!(serde_json::to_string(&scene).unwrap(), r#""Main""#);
        assert_eq!(
            serde_json::from_str::<SceneName>(r#""Main""#).unwrap(),
            scene
        );
        let mut levels = std::collections::HashMap::new();
        levels.insert(InputName::from("Mic"), 1);
        assert_eq!(levels.get("Mic"), Some(&1));
        assert_eq!(scene.to_string(), "Main");
    }

    #[test]
    fn a_uuid_carries_identity_only_when_it_is_neither_empty_nor_nil() {
        assert_eq!(ObsUuid::parse(""), None);
        assert_eq!(ObsUuid::parse(NIL_UUID), None);
        assert_eq!(
            ObsUuid::parse("00000000-0000-0000-0000-000000000001").as_deref(),
            Some("00000000-0000-0000-0000-000000000001")
        );
    }

    #[test]
    fn a_reference_keeps_its_stored_shape_and_refuses_a_uuid_without_identity() {
        let stored = r#"{"name":"Mic","uuid":"mic-1"}"#;
        let parsed: ObsRef<String> = serde_json::from_str(stored).unwrap();
        assert_eq!(parsed, reference("Mic", Some("mic-1")));
        assert_eq!(serde_json::to_string(&parsed).unwrap(), stored);
        assert_eq!(
            serde_json::to_string(&reference("Mic", None)).unwrap(),
            r#"{"name":"Mic","uuid":null}"#
        );
        for empty in [
            r#"{"name":"Mic","uuid":""}"#,
            &stored.replace("mic-1", NIL_UUID),
        ] {
            assert!(serde_json::from_str::<ObsRef<String>>(empty).is_err());
        }
    }

    #[test]
    fn a_known_uuid_never_falls_back_to_a_name() {
        let cases = [
            (reference("Mic", Some("one")), "Renamed", Some("one"), true),
            (reference("Mic", Some("one")), "Mic", Some("two"), false),
            (reference("Mic", Some("one")), "Mic", None, false),
            (reference("Mic", None), "Mic", None, true),
            (reference("Mic", None), "Mic", Some("one"), false),
            (reference("Mic", None), "Other", None, false),
        ];
        for (target, name, uuid, expected) in cases {
            assert_eq!(
                target.matches(name, uuid),
                expected,
                "{target:?} vs {name} {uuid:?}"
            );
        }
    }

    #[derive(Debug, PartialEq)]
    enum Outcome {
        Unique(String),
        Missing,
        Ambiguous,
    }

    fn outcome(resolution: Resolution<'_, ObsRef<String>>) -> Outcome {
        match resolution {
            Resolution::Unique(found) => Outcome::Unique(found.name.clone()),
            Resolution::Missing => Outcome::Missing,
            Resolution::Ambiguous => Outcome::Ambiguous,
        }
    }

    #[test]
    fn resolution_needs_exactly_one_identity_match_and_a_unique_name() {
        let cases = [
            (
                "rename by uuid",
                reference("Old", Some("one")),
                vec![reference("Renamed", Some("one"))],
                Outcome::Unique("Renamed".into()),
            ),
            (
                "name reused with a new uuid",
                reference("Old", Some("one")),
                vec![reference("Old", Some("two"))],
                Outcome::Missing,
            ),
            (
                "duplicate uuid",
                reference("Old", Some("one")),
                vec![
                    reference("Old", Some("one")),
                    reference("Copy", Some("one")),
                ],
                Outcome::Ambiguous,
            ),
            (
                "duplicate name",
                reference("Mic", Some("one")),
                vec![reference("Mic", Some("one")), reference("Mic", Some("two"))],
                Outcome::Ambiguous,
            ),
            (
                "name-only target",
                reference("Mic", None),
                vec![reference("Mic", None), reference("Camera", None)],
                Outcome::Unique("Mic".into()),
            ),
            (
                "name-only target after OBS reported a uuid",
                reference("Mic", None),
                vec![reference("Mic", Some("one"))],
                Outcome::Missing,
            ),
            (
                "duplicate name-only objects",
                reference("Mic", None),
                vec![reference("Mic", None), reference("Mic", None)],
                Outcome::Ambiguous,
            ),
            (
                "empty inventory",
                reference("Mic", None),
                vec![],
                Outcome::Missing,
            ),
        ];
        for (case, target, items, expected) in cases {
            assert_eq!(outcome(resolve(&items, &target)), expected, "{case}");
        }
    }

    #[test]
    fn a_set_is_distinct_only_when_no_two_targets_share_a_name_or_an_identity() {
        let cases = [
            ("empty", vec![], true),
            (
                "different names and uuids",
                vec![
                    reference("Mic", Some("one")),
                    reference("Desk", Some("two")),
                ],
                true,
            ),
            (
                "same name, different uuids",
                vec![reference("Mic", Some("one")), reference("Mic", Some("two"))],
                false,
            ),
            (
                "same uuid, different names",
                vec![
                    reference("Mic", Some("one")),
                    reference("Desk", Some("one")),
                ],
                false,
            ),
            (
                "name-only and identified with one name",
                vec![reference("Mic", None), reference("Mic", Some("one"))],
                false,
            ),
            (
                "different name-only targets",
                vec![reference("Mic", None), reference("Desk", None)],
                true,
            ),
        ];
        for (case, targets, expected) in cases {
            let targets: Vec<&ObsRef<String>> = targets.iter().collect();
            assert_eq!(targets_distinct(&targets), expected, "{case}");
        }
    }
}

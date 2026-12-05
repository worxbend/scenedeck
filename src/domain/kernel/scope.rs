//! The production scope a command or read is bound to.

use serde::{Deserialize, Serialize};

/// The OBS endpoint and scene collection a command or read is bound to.
///
/// An empty field means that part is not known yet: no endpoint is saved, or
/// OBS has not reported its current scene collection.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProductionScope {
    pub(crate) endpoint: String,
    pub(crate) collection: String,
}

impl ProductionScope {
    /// A scene collection is known, whatever the endpoint.
    pub(crate) fn has_collection(&self) -> bool {
        !self.collection.is_empty()
    }

    /// Both the endpoint and the scene collection are known.
    pub(crate) fn is_bound(&self) -> bool {
        !self.endpoint.is_empty() && self.has_collection()
    }

    /// `other` is this scope, and this scope is bound.
    pub(crate) fn matches(&self, other: &Self) -> bool {
        self.is_bound() && self == other
    }

    /// `other` is this scope, and this scope names a scene collection.
    pub(crate) fn matches_collection(&self, other: &Self) -> bool {
        self.has_collection() && self == other
    }
}

#[cfg(test)]
mod tests {
    use super::ProductionScope;

    fn scope(endpoint: &str, collection: &str) -> ProductionScope {
        ProductionScope {
            endpoint: endpoint.into(),
            collection: collection.into(),
        }
    }

    #[test]
    fn a_scope_is_bound_only_when_both_parts_are_known() {
        for (endpoint, collection, has_collection, bound) in [
            ("", "", false, false),
            ("obs:4455", "", false, false),
            ("", "Show", true, false),
            ("obs:4455", "Show", true, true),
        ] {
            let scope = scope(endpoint, collection);
            assert_eq!(scope.has_collection(), has_collection, "{scope:?}");
            assert_eq!(scope.is_bound(), bound, "{scope:?}");
        }
    }

    #[test]
    fn an_unbound_scope_matches_nothing_not_even_itself() {
        for unbound in [scope("", ""), scope("obs:4455", ""), scope("", "Show")] {
            assert!(!unbound.matches(&unbound.clone()), "{unbound:?}");
        }
        let bound = scope("obs:4455", "Show");
        assert!(bound.matches(&bound.clone()));
        assert!(!bound.matches(&scope("obs:4455", "Other")));
        assert!(!bound.matches(&scope("other:4455", "Show")));
    }

    #[test]
    fn a_collection_match_needs_only_the_collection_and_still_compares_both_parts() {
        assert!(!scope("obs:4455", "").matches_collection(&scope("obs:4455", "")));
        assert!(scope("", "Show").matches_collection(&scope("", "Show")));
        assert!(!scope("obs:4455", "Show").matches_collection(&scope("other:4455", "Show")));
        assert!(!scope("obs:4455", "Show").matches_collection(&scope("obs:4455", "Other")));
    }
}

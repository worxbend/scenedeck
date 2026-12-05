//! The OBS profiles and scene collections an operator picks between, each
//! list with the one OBS uses now.

use crate::domain::kernel::identity::obs_name;

obs_name!(
    /// The name of an OBS profile, `profileName` in the protocol. OBS keeps
    /// it unique, and the user can rename it.
    ProfileName
);

obs_name!(
    /// The name of an OBS scene collection, `sceneCollectionName` in the
    /// protocol. OBS keeps it unique, and the user can rename it.
    CollectionName
);

/// Named OBS resources plus the currently selected item.
#[derive(Debug, Default, Clone)]
pub(crate) struct ObsNamedList<N> {
    /// Available resource names in OBS order.
    pub(crate) items: Vec<N>,
    /// Current resource name, if OBS reported one.
    pub(crate) current: Option<N>,
}

/// The OBS profiles, and the one OBS uses now.
pub(crate) type ProfileList = ObsNamedList<ProfileName>;

/// The OBS scene collections, and the one OBS uses now.
pub(crate) type CollectionList = ObsNamedList<CollectionName>;

impl<N: From<String>> ObsNamedList<N> {
    /// The names OBS listed, in its order, and the one it reported current.
    pub(crate) fn reported(items: Vec<String>, current: String) -> Self {
        Self {
            items: items.into_iter().map(N::from).collect(),
            current: Some(N::from(current)),
        }
    }
}

impl<N: PartialEq> ObsNamedList<N> {
    /// Position of the current item inside `items`, if both are known.
    pub(crate) fn current_index(&self) -> Option<usize> {
        self.current
            .as_ref()
            .and_then(|current| self.items.iter().position(|item| item == current))
    }

    /// Whether the list contains any selectable items.
    pub(crate) fn has_items(&self) -> bool {
        !self.items.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collections(items: &[&str], current: Option<&str>) -> CollectionList {
        CollectionList {
            items: items.iter().copied().map(CollectionName::from).collect(),
            current: current.map(CollectionName::from),
        }
    }

    #[test]
    fn current_index_finds_reported_item() {
        let list = ProfileList::reported(vec!["One".into(), "Two".into()], "Two".into());

        assert_eq!(list.items, ["One", "Two"]);
        assert_eq!(list.current_index(), Some(1));
        assert!(list.has_items());
    }

    #[test]
    fn current_index_is_absent_when_current_is_missing_or_unknown() {
        let missing = collections(&["One"], Some("Two"));
        let unknown = collections(&["One"], None);

        assert_eq!(missing.current_index(), None);
        assert_eq!(unknown.current_index(), None);
        assert!(!CollectionList::default().has_items());
    }
}

//! The production scope `AppState` binds commands and reads to, kept with the
//! facts it is derived from.

use super::AppState;
use crate::domain::connection::obs_lists::{CollectionList, CollectionName};
use crate::domain::kernel::scope::ProductionScope;
use crate::storage::config::AppConfig;

/// The connected endpoint, the saved endpoint and the scene collections, with
/// the production scope they name.
///
/// Every write recomputes the scope, so readers borrow it instead of building
/// two strings on each comparison; previews, audio cards and navigation
/// compare it many times a second.
#[derive(Debug, Clone, Default)]
pub(crate) struct ProductionScopeState {
    /// The endpoint of the connected session; `None` while disconnected.
    connected_endpoint: Option<String>,
    /// The saved endpoint's key, which names the scope while disconnected.
    saved_endpoint: Option<String>,
    /// The scene collections OBS reported, and its current one.
    collections: CollectionList,
    current: ProductionScope,
}

impl ProductionScopeState {
    pub(super) fn new(saved_endpoint: Option<String>) -> Self {
        let mut state = Self {
            saved_endpoint,
            ..Self::default()
        };
        state.rebind();
        state
    }

    /// The connected endpoint, else the saved one, with the current scene
    /// collection. A part that is not known is empty.
    pub(crate) const fn current(&self) -> &ProductionScope {
        &self.current
    }

    pub(crate) fn connected_endpoint(&self) -> Option<&str> {
        self.connected_endpoint.as_deref()
    }

    pub(crate) const fn collections(&self) -> &CollectionList {
        &self.collections
    }

    pub(crate) fn current_collection(&self) -> Option<&str> {
        self.collections.current.as_deref()
    }

    pub(crate) fn connect(&mut self, endpoint: String) {
        self.connected_endpoint = Some(endpoint);
        self.rebind();
    }

    /// Forget the session's endpoint and every collection it reported.
    pub(crate) fn disconnect(&mut self) {
        self.connected_endpoint = None;
        self.collections = CollectionList::default();
        self.rebind();
    }

    /// OBS reported its scene collections and its current one.
    pub(crate) fn observe_collections(&mut self, collections: CollectionList) {
        self.collections = collections;
        self.rebind();
    }

    /// Replace only the current scene collection; `None` forgets it.
    pub(crate) fn set_collection(&mut self, collection: Option<&str>) {
        self.collections.current = collection.map(CollectionName::from);
        self.rebind();
    }

    fn save_endpoint(&mut self, saved_endpoint: Option<String>) {
        self.saved_endpoint = saved_endpoint;
        self.rebind();
    }

    fn rebind(&mut self) {
        self.current = ProductionScope {
            endpoint: (self.connected_endpoint.as_ref())
                .or(self.saved_endpoint.as_ref())
                .cloned()
                .unwrap_or_default(),
            collection: self.current_collection().unwrap_or_default().to_owned(),
        };
    }
}

impl AppState {
    pub(crate) const fn workflow_scope(&self) -> &ProductionScope {
        self.scope.current()
    }

    /// Edit the cached config. The disconnected production scope names the
    /// saved endpoint, so it follows the edit.
    pub(crate) fn edit_config(&mut self, update: impl FnOnce(&mut AppConfig)) {
        update(&mut self.config);
        self.scope
            .save_endpoint(self.config.obs.endpoint_key().map(String::from));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope(endpoint: &str, collection: &str) -> ProductionScope {
        ProductionScope {
            endpoint: endpoint.into(),
            collection: collection.into(),
        }
    }

    #[test]
    fn the_scope_names_the_connected_endpoint_else_the_saved_one() {
        let mut state = ProductionScopeState::new(Some("saved:4455".into()));
        assert_eq!(state.current(), &scope("saved:4455", ""));

        state.connect("live:4455".into());
        state.set_collection(Some("Show"));
        assert_eq!(state.current(), &scope("live:4455", "Show"));
        assert_eq!(state.connected_endpoint(), Some("live:4455"));

        state.save_endpoint(Some("other:4455".into()));
        assert_eq!(state.current(), &scope("live:4455", "Show"));

        state.disconnect();
        assert_eq!(state.current(), &scope("other:4455", ""));
        assert_eq!(state.connected_endpoint(), None);

        state.save_endpoint(None);
        assert_eq!(state.current(), &ProductionScope::default());
    }

    #[test]
    fn the_scope_follows_the_reported_collections_and_disconnect_forgets_them() {
        let mut state = ProductionScopeState::new(None);
        state.connect("live:4455".into());
        state.observe_collections(CollectionList {
            items: vec!["Show".into(), "Rehearsal".into()],
            current: Some("Rehearsal".into()),
        });
        assert_eq!(state.current_collection(), Some("Rehearsal"));
        assert_eq!(state.current(), &scope("live:4455", "Rehearsal"));

        state.set_collection(None);
        assert_eq!(state.current(), &scope("live:4455", ""));
        assert_eq!(state.collections().items, ["Show", "Rehearsal"]);

        state.disconnect();
        assert!(!state.collections().has_items());
        assert_eq!(state.current_collection(), None);
    }
}

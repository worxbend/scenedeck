//! Local curation follows the observed connection and collection.

use std::collections::HashMap;

use crate::domain::revision::Generation;
use crate::storage::{
    error::StorageError,
    registry::SceneRegistry,
    show_workspaces::{CurationTarget, ShowWorkspaceStore, WorkspaceKey},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RegistryStatus {
    Ready,
    Loading,
    Failed(String),
    /// The registry lane was already full, so this load was not started.
    QueueFull,
    Unavailable,
}

#[derive(Debug, Clone)]
pub(crate) struct ShowRegistryState {
    pub target: CurationTarget,
    pub generation: Generation,
    pub revision: Generation,
    pub status: RegistryStatus,
    cache: HashMap<CurationTarget, SceneRegistry>,
    /// Reads not yet written. Clones share it, so a later save on this state
    /// still protects a workspace this state opened.
    show_store: ShowWorkspaceStore,
}

impl Default for ShowRegistryState {
    fn default() -> Self {
        Self {
            target: CurationTarget::legacy(),
            generation: Generation::default(),
            revision: Generation::default(),
            status: RegistryStatus::Ready,
            cache: HashMap::new(),
            show_store: ShowWorkspaceStore::new(),
        }
    }
}

impl ShowRegistryState {
    pub(crate) fn show_store(&self) -> &ShowWorkspaceStore {
        &self.show_store
    }
}

impl super::AppState {
    fn remember_registry(&mut self) {
        if self.show_registry.status == RegistryStatus::Ready {
            self.show_registry
                .cache
                .insert(self.show_registry.target.clone(), self.registry.clone());
        }
    }

    pub(crate) fn invalidate_registry_selection(&mut self) {
        self.remember_registry();
        self.show_registry.generation.advance();
        self.show_registry.status = RegistryStatus::Unavailable;
    }

    pub(crate) fn desired_registry_target(&self) -> Option<CurationTarget> {
        if !self.obs_status.is_connected() {
            return None;
        }
        let collection = self
            .scope
            .current_collection()
            .filter(|name| !name.is_empty())?;
        Some(CurationTarget::workspace(WorkspaceKey {
            connection: self
                .connected_connection_id
                .clone()
                .unwrap_or_else(|| self.config.connection_id.clone()),
            endpoint: self.scope.connected_endpoint()?.to_owned(),
            collection: collection.to_owned(),
        }))
    }

    /// Returns a generation ticket only when disk loading is necessary.
    pub(crate) fn select_registry(&mut self, target: CurationTarget) -> Option<u64> {
        if self.show_registry.target == target
            && matches!(
                self.show_registry.status,
                RegistryStatus::Ready | RegistryStatus::Loading
            )
        {
            return None;
        }
        self.remember_registry();
        self.show_registry.generation.advance();
        self.show_registry.target = target;
        if let Some(registry) = self.show_registry.cache.get(&self.show_registry.target) {
            self.registry = registry.clone();
            self.show_registry.status = RegistryStatus::Ready;
            None
        } else {
            self.registry = SceneRegistry::default();
            self.show_registry.status = RegistryStatus::Loading;
            Some(self.show_registry.generation.get())
        }
    }

    /// The workspace epoch and registry generation that scope audio health,
    /// present only while the desired registry is loaded.
    pub(crate) fn audio_health_scope(&self) -> Option<(u64, u64)> {
        (self.show_registry.status == RegistryStatus::Ready
            && self.desired_registry_target().as_ref() == Some(&self.show_registry.target))
        .then_some((
            self.workspace.epoch.get(),
            self.show_registry.generation.get(),
        ))
    }

    pub(crate) fn accepts_registry_load(&self, generation: u64, target: &CurationTarget) -> bool {
        self.show_registry.generation.is_current(generation)
            && &self.show_registry.target == target
            && self.show_registry.status == RegistryStatus::Loading
    }

    pub(crate) fn publish_registry_import(
        &mut self,
        target: CurationTarget,
        registry: SceneRegistry,
    ) {
        // The exclusive import gate has refused edits since admission. If the
        // user returned to this cached workspace meanwhile, its accepted import
        // is still authoritative; a generation mismatch must not resurrect the
        // pre-import snapshot on the next edit. A pending load reads it from disk.
        if self.show_registry.target == target && self.show_registry.status == RegistryStatus::Ready
        {
            self.registry = registry.clone();
            self.show_registry.generation.advance();
        }
        self.show_registry.cache.insert(target, registry);
    }

    pub(crate) fn finish_registry_load(
        &mut self,
        generation: u64,
        target: &CurationTarget,
        result: Result<SceneRegistry, StorageError>,
    ) {
        if !self.accepts_registry_load(generation, target) {
            return;
        }
        match result {
            Ok(registry) => {
                self.registry = registry;
                self.show_registry.status = RegistryStatus::Ready;
            }
            Err(error) => self.show_registry.status = RegistryStatus::Failed(error.to_string()),
        }
    }

    /// Record that the registry lane rejected this load because its queue was full.
    pub(crate) fn mark_registry_queue_full(&mut self, generation: u64, target: &CurationTarget) {
        if self.accepts_registry_load(generation, target) {
            self.show_registry.status = RegistryStatus::QueueFull;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn late_load_is_rejected_and_unsaved_workspace_intent_survives_switching() {
        let mut state = crate::controller::test_support::state::app_state();
        let a = CurationTarget::LegacyRegistry("a.json".into());
        let b = CurationTarget::LegacyRegistry("b.json".into());
        let first = state.select_registry(a.clone()).unwrap();
        let second = state.select_registry(b.clone()).unwrap();
        state.finish_registry_load(first, &a, Ok(SceneRegistry::default()));
        assert_eq!(state.show_registry.status, RegistryStatus::Loading);
        state.finish_registry_load(second, &b, Ok(SceneRegistry::default()));
        state
            .registry
            .set_scene_icon("Camera", Some("accepted but unsaved"));
        state.invalidate_registry_selection();
        state.select_registry(a.clone());
        state.invalidate_registry_selection();
        assert!(state.select_registry(b).is_none());
        assert_eq!(
            state.registry.scene_icon("Camera"),
            Some("accepted but unsaved")
        );
        assert_eq!(state.show_registry.status, RegistryStatus::Ready);
    }

    #[test]
    fn a_full_queue_is_recorded_only_for_the_load_in_progress() {
        let mut state = crate::controller::test_support::state::app_state();
        let target = CurationTarget::LegacyRegistry("full.json".into());
        let generation = state.select_registry(target.clone()).unwrap();
        state.mark_registry_queue_full(generation.wrapping_sub(1), &target);
        assert_eq!(state.show_registry.status, RegistryStatus::Loading);
        state.mark_registry_queue_full(generation, &target);
        assert_eq!(state.show_registry.status, RegistryStatus::QueueFull);
    }
}

//! The saved show workspaces: one document, its cap, and the writes that
//! publish a read's use.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::file::{self, read_store};
use super::recency::{self, now_unix_ms, RecentRead};
use super::target::{LoadedWorkspace, WorkspaceKey};
use crate::storage::error::{ForFile, StorageError, StoreFile, StoreRule};
use crate::storage::registry::{read_registry_from_path, SceneRegistry};

/// Creating a workspace past this count drops the least recently used one.
pub(crate) const MAX_WORKSPACES: usize = 64;

#[derive(Serialize, Deserialize)]
pub(super) struct StoredWorkspace {
    pub(super) key: WorkspaceKey,
    pub(super) registry: SceneRegistry,
    /// Zero for entries written before use was tracked: oldest first.
    #[serde(default)]
    pub(super) last_used_unix_ms: u64,
}

#[derive(Serialize, Deserialize)]
pub(super) struct WorkspaceStore {
    pub(super) version: u32,
    #[serde(default)]
    pub(super) legacy_owner: Option<WorkspaceKey>,
    #[serde(default)]
    pub(super) entries: Vec<StoredWorkspace>,
}

impl Default for WorkspaceStore {
    fn default() -> Self {
        Self {
            version: 1,
            legacy_owner: None,
            entries: Vec::new(),
        }
    }
}

impl WorkspaceStore {
    fn mark_used(&mut self, reads: &[RecentRead]) {
        for read in reads {
            if let Some(entry) = self.entries.iter_mut().find(|entry| entry.key == read.key) {
                entry.last_used_unix_ms = entry.last_used_unix_ms.max(read.unix_ms);
            }
        }
    }

    /// Never drops `keep` or the legacy owner, so a clock that moved backwards
    /// cannot evict the workspace being opened. Equal stamps drop the earlier
    /// entry first.
    fn evict_least_recently_used(&mut self, keep: &WorkspaceKey) -> Vec<WorkspaceKey> {
        let mut evicted = Vec::new();
        while self.entries.len() > MAX_WORKSPACES {
            let oldest = self
                .entries
                .iter()
                .enumerate()
                .filter(|(_, entry)| {
                    &entry.key != keep && Some(&entry.key) != self.legacy_owner.as_ref()
                })
                .min_by_key(|(_, entry)| entry.last_used_unix_ms)
                .map(|(index, _)| index);
            let Some(index) = oldest else {
                break;
            };
            evicted.push(self.entries.remove(index).key);
        }
        evicted
    }
}

pub(super) fn read_workspace(
    path: &Path,
    key: &WorkspaceKey,
) -> Result<SceneRegistry, StorageError> {
    read_store(path)?
        .entries
        .into_iter()
        .find(|entry| &entry.key == key)
        .map(|entry| entry.registry)
        .ok_or_else(StorageError::missing_show_workspace)
}

/// The registry stored for `key`, with its use remembered for the next write.
fn read_hit(path: &Path, key: &WorkspaceKey, store: &WorkspaceStore) -> Option<SceneRegistry> {
    let entry = store.entries.iter().find(|entry| &entry.key == key)?;
    recency::remember_read(RecentRead {
        path: path.to_path_buf(),
        key: key.clone(),
        unix_ms: now_unix_ms(),
    });
    Some(entry.registry.clone())
}

pub(super) fn load_or_create(
    path: &Path,
    key: &WorkspaceKey,
    legacy: Option<&Path>,
) -> Result<LoadedWorkspace, StorageError> {
    if let Some(registry) = read_hit(path, key, &read_store(path)?) {
        return Ok(LoadedWorkspace::kept(registry));
    }
    let _lock = crate::storage::lock::lock_store(path).for_file(StoreFile::ShowWorkspaces)?;
    let mut store = read_store(path)?;
    if let Some(registry) = read_hit(path, key, &store) {
        return Ok(LoadedWorkspace::kept(registry));
    }
    let registry = match legacy.filter(|_| store.legacy_owner.is_none()) {
        Some(source) => {
            let registry = read_registry_from_path(source)?;
            store.legacy_owner = Some(key.clone());
            registry
        }
        None => SceneRegistry::default(),
    };
    store.entries.push(StoredWorkspace {
        key: key.clone(),
        registry: registry.clone(),
        last_used_unix_ms: now_unix_ms(),
    });
    let evicted = commit(path, store, |store| store.evict_least_recently_used(key))?;
    Ok(LoadedWorkspace { registry, evicted })
}

/// Write `store` with the read hits recorded since its last write. `edit`
/// runs after those hits apply, so eviction sees every recent read.
fn commit<T>(
    path: &Path,
    mut store: WorkspaceStore,
    edit: impl FnOnce(&mut WorkspaceStore) -> T,
) -> Result<T, StorageError> {
    let reads = recency::pending_reads(path);
    store.mark_used(&reads);
    let outcome = edit(&mut store);
    file::write_store(path, &store)?;
    recency::forget_reads(&reads);
    Ok(outcome)
}

pub(super) fn replace_workspace(
    path: &Path,
    key: &WorkspaceKey,
    registry: &SceneRegistry,
) -> Result<(), StorageError> {
    let mut applied = Vec::new();
    crate::storage::store::transact(
        crate::storage::store::Transaction {
            path,
            file: StoreFile::ShowWorkspaces,
            limit: crate::storage::small_file::WORKSPACE_STORE_LIMIT,
        },
        file::decode_store,
        |mut store| {
            let entry = store
                .entries
                .iter_mut()
                .find(|entry| &entry.key == key)
                .ok_or_else(StorageError::missing_show_workspace)?;
            entry.registry = registry.clone();
            entry.last_used_unix_ms = now_unix_ms();
            applied = recency::pending_reads(path);
            store.mark_used(&applied);
            Ok(store)
        },
        file::encode_store,
        file::workspace_cap,
    )?;
    recency::forget_reads(&applied);
    Ok(())
}

pub(super) fn validate(store: &WorkspaceStore) -> Result<(), StorageError> {
    let mut keys = std::collections::HashSet::new();
    if store.version != 1
        || store
            .entries
            .iter()
            .any(|entry| !entry.key.is_complete() || !keys.insert(&entry.key))
    {
        return Err(StorageError::rejected(
            StoreFile::ShowWorkspaces,
            StoreRule::UnsupportedShowWorkspaceStore,
        ));
    }
    Ok(())
}

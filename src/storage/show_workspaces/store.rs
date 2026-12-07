//! The saved show workspaces: one document, its cap, and the writes that
//! publish a read's use.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::file::{self, read_store};
use super::recency::{Recency, RecentRead};
use super::target::{LoadedWorkspace, WorkspaceKey};
use crate::storage::error::{ForFile, StorageError, StoreFile, StoreRule};
use crate::storage::registry::{read_registry_from_path, SceneRegistry};

/// Creating a workspace past this count drops the least recently used one.
pub(crate) const MAX_WORKSPACES: usize = 64;

/// The show-workspace reads this owner has not written yet.
///
/// Cloning shares that record. A read protects a workspace from eviction only
/// when a later write uses the same store, and the caller supplies the time.
#[derive(Clone, Debug)]
pub(crate) struct ShowWorkspaceStore {
    recency: Recency,
}

impl ShowWorkspaceStore {
    pub(crate) fn new() -> Self {
        Self {
            recency: Recency::new(),
        }
    }

    pub(super) fn remember_read(&self, path: &Path, key: &WorkspaceKey, now: u64) {
        self.recency.remember(path, key, now);
    }

    pub(super) fn pending_reads(&self, path: &Path) -> Vec<RecentRead> {
        self.recency.pending(path)
    }

    pub(super) fn forget_reads(&self, applied: &[RecentRead]) {
        self.recency.forget(applied);
    }
}

#[derive(Serialize, Deserialize)]
pub(super) struct StoredWorkspace {
    pub(super) key: WorkspaceKey,
    /// On disk the key stays `registry`: existing files and the golden fixture use it.
    #[serde(rename = "registry")]
    pub(super) curation: SceneRegistry,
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
        .map(|entry| entry.curation)
        .ok_or_else(StorageError::missing_show_workspace)
}

/// The curation stored for `key`, with its use remembered on `shows`.
fn read_hit(
    path: &Path,
    key: &WorkspaceKey,
    saved: &mut WorkspaceStore,
    shows: &ShowWorkspaceStore,
    now: u64,
) -> Option<SceneRegistry> {
    let index = saved.entries.iter().position(|entry| &entry.key == key)?;
    shows.remember_read(path, key, now);
    Some(saved.entries.swap_remove(index).curation)
}

pub(super) fn load_or_create(
    path: &Path,
    key: &WorkspaceKey,
    legacy: Option<&Path>,
    shows: &ShowWorkspaceStore,
    now: u64,
) -> Result<LoadedWorkspace, StorageError> {
    let mut saved = read_store(path)?;
    if let Some(registry) = read_hit(path, key, &mut saved, shows, now) {
        return Ok(LoadedWorkspace::kept(registry));
    }
    let _lock = crate::storage::lock::lock_store(path).for_file(StoreFile::ShowWorkspaces)?;
    let mut saved = read_store(path)?;
    if let Some(registry) = read_hit(path, key, &mut saved, shows, now) {
        return Ok(LoadedWorkspace::kept(registry));
    }
    let registry = match legacy.filter(|_| saved.legacy_owner.is_none()) {
        Some(source) => {
            let registry = read_registry_from_path(source)?;
            saved.legacy_owner = Some(key.clone());
            registry
        }
        None => SceneRegistry::default(),
    };
    saved.entries.push(StoredWorkspace {
        key: key.clone(),
        curation: registry.clone(),
        last_used_unix_ms: now,
    });
    let evicted = commit(path, shows, saved, |saved| {
        saved.evict_least_recently_used(key)
    })?;
    Ok(LoadedWorkspace {
        curation: registry,
        evicted,
    })
}

/// Write `saved` with the read hits recorded on `shows` since its last write.
/// `edit` runs after those hits apply, so eviction sees every recent read.
fn commit<T>(
    path: &Path,
    shows: &ShowWorkspaceStore,
    mut saved: WorkspaceStore,
    edit: impl FnOnce(&mut WorkspaceStore) -> T,
) -> Result<T, StorageError> {
    let reads = stamp_pending_reads(shows, path, &mut saved);
    let outcome = edit(&mut saved);
    file::write_store(path, &saved)?;
    shows.forget_reads(&reads);
    Ok(outcome)
}

pub(super) fn replace_workspace(
    path: &Path,
    key: &WorkspaceKey,
    curation: &SceneRegistry,
    shows: &ShowWorkspaceStore,
    now: u64,
) -> Result<(), StorageError> {
    let mut applied = Vec::new();
    crate::storage::store::transact(
        crate::storage::store::Transaction {
            path,
            file: StoreFile::ShowWorkspaces,
            limit: crate::storage::small_file::WORKSPACE_STORE_LIMIT,
        },
        file::decode_store,
        |mut saved| {
            let entry = saved
                .entries
                .iter_mut()
                .find(|entry| &entry.key == key)
                .ok_or_else(StorageError::missing_show_workspace)?;
            entry.curation = curation.clone();
            entry.last_used_unix_ms = entry.last_used_unix_ms.max(now);
            applied = stamp_pending_reads(shows, path, &mut saved);
            Ok(saved)
        },
        file::encode_store,
        file::workspace_cap,
    )?;
    shows.forget_reads(&applied);
    Ok(())
}

fn stamp_pending_reads(
    shows: &ShowWorkspaceStore,
    path: &Path,
    saved: &mut WorkspaceStore,
) -> Vec<RecentRead> {
    let reads = shows.pending_reads(path);
    saved.mark_used(&reads);
    reads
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

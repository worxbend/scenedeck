//! Where a curation edit is stored: the legacy file, or one show workspace.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::store;
use crate::domain::connection::id::ConnectionId;
use crate::storage::error::StorageError;
use crate::storage::registry::{read_registry_from_path, write_registry_to_path, SceneRegistry};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(crate) struct WorkspaceKey {
    pub connection: ConnectionId,
    pub endpoint: String,
    pub collection: String,
}

impl WorkspaceKey {
    /// Every part names something: a stored key with an empty part is corrupt.
    pub(super) fn is_complete(&self) -> bool {
        [self.connection.as_str(), &self.endpoint, &self.collection]
            .iter()
            .all(|part| !part.is_empty())
    }
}

/// Capture this destination at edit admission, never at worker execution time.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum CurationTarget {
    LegacyRegistry(PathBuf),
    ShowWorkspace { path: PathBuf, key: WorkspaceKey },
}

impl CurationTarget {
    pub(crate) fn legacy() -> Self {
        Self::LegacyRegistry(crate::storage::xdg::registry_path())
    }

    pub(crate) fn workspace(key: WorkspaceKey) -> Self {
        Self::ShowWorkspace {
            path: crate::storage::xdg::show_workspaces_path(),
            key,
        }
    }

    pub(crate) fn read(&self) -> Result<SceneRegistry, StorageError> {
        match self {
            Self::LegacyRegistry(path) => Ok(read_registry_from_path(path)?),
            Self::ShowWorkspace { path, key } => store::read_workspace(path, key),
        }
    }

    pub(crate) fn write(
        &self,
        curation: &SceneRegistry,
        shows: &store::ShowWorkspaceStore,
        now: u64,
    ) -> Result<(), StorageError> {
        match self {
            Self::LegacyRegistry(path) => write_registry_to_path(path, curation),
            Self::ShowWorkspace { path, key } => {
                store::replace_workspace(path, key, curation, shows, now)
            }
        }
    }

    /// Adopt legacy data at most once, in the same atomic write as its owner.
    /// The source file is never modified or removed. A refused/corrupt source
    /// must fail the migration rather than adopt a defaults-based replacement.
    /// A hit writes nothing, so it takes no file lock; its use is recorded on
    /// `shows` until a later write through that same store. A miss checks
    /// again under the lock, so a creation never races another process.
    pub(crate) fn load_or_create(
        &self,
        legacy: Option<&Path>,
        shows: &store::ShowWorkspaceStore,
        now: u64,
    ) -> Result<LoadedWorkspace, StorageError> {
        let Self::ShowWorkspace { path, key } = self else {
            return self.read().map(LoadedWorkspace::kept);
        };
        store::load_or_create(path, key, legacy, shows, now)
    }
}

/// The selected workspace's curation, and any workspaces its creation dropped.
#[derive(Debug)]
pub(crate) struct LoadedWorkspace {
    pub curation: SceneRegistry,
    /// Dropped to stay within [`super::MAX_WORKSPACES`], least recently used first.
    pub evicted: Vec<WorkspaceKey>,
}

impl LoadedWorkspace {
    pub(super) fn kept(curation: SceneRegistry) -> Self {
        Self {
            curation,
            evicted: Vec::new(),
        }
    }
}

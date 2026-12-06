//! Reads whose use is not on disk yet.
//!
//! Opening a workspace must not rewrite the file. The show-workspace store
//! that saw the read keeps the stamp until a later write through that same
//! store. A different store does not see it.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use super::target::WorkspaceKey;
use crate::infra::sync::lock_or_recover;

/// A read hit not yet written to its file.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct RecentRead {
    pub(super) path: PathBuf,
    pub(super) key: WorkspaceKey,
    pub(super) unix_ms: u64,
}

/// Reads one [`super::store::ShowWorkspaceStore`] has not folded into a file.
#[derive(Clone, Debug)]
pub(super) struct Recency {
    reads: Arc<Mutex<Vec<RecentRead>>>,
}

impl Recency {
    pub(super) fn new() -> Self {
        Self {
            reads: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub(super) fn remember(&self, path: &Path, key: &WorkspaceKey, unix_ms: u64) {
        let read = RecentRead {
            path: path.to_path_buf(),
            key: key.clone(),
            unix_ms,
        };
        let mut reads = lock_or_recover(&self.reads);
        reads.retain(|known| known.path != read.path || known.key != read.key);
        reads.push(read);
    }

    pub(super) fn pending(&self, path: &Path) -> Vec<RecentRead> {
        lock_or_recover(&self.reads)
            .iter()
            .filter(|read| read.path == path)
            .cloned()
            .collect()
    }

    pub(super) fn forget(&self, applied: &[RecentRead]) {
        lock_or_recover(&self.reads).retain(|read| !applied.contains(read));
    }
}

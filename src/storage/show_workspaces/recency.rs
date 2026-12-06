//! Reads whose use is not on disk yet.
//!
//! Opening a workspace must not rewrite the file. The next write to the same
//! path in this process applies these stamps, so a workspace that was only
//! read is not the first one evicted.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use super::target::WorkspaceKey;
use crate::infra::sync::lock_or_recover;

/// A read hit not yet written to its store.
#[derive(Clone, PartialEq)]
pub(super) struct RecentRead {
    pub(super) path: PathBuf,
    pub(super) key: WorkspaceKey,
    pub(super) unix_ms: u64,
}

/// Reading a workspace must not cost a write, so its use waits here for the
/// next write to the same store in this process.
static RECENT_READS: Mutex<Vec<RecentRead>> = Mutex::new(Vec::new());

pub(super) fn remember_read(read: RecentRead) {
    let mut reads = lock_or_recover(&RECENT_READS);
    reads.retain(|known| known.path != read.path || known.key != read.key);
    reads.push(read);
}

pub(super) fn pending_reads(path: &Path) -> Vec<RecentRead> {
    lock_or_recover(&RECENT_READS)
        .iter()
        .filter(|read| read.path == path)
        .cloned()
        .collect()
}

pub(super) fn forget_reads(applied: &[RecentRead]) {
    lock_or_recover(&RECENT_READS).retain(|read| !applied.contains(read));
}

/// Before the epoch counts as never used; the entry only becomes the first
/// eviction candidate.
pub(super) fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
        })
}

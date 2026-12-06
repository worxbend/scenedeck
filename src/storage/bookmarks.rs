//! Explicit operator bookmarks, independent of optional automatic session history.

use super::error::{ForFile, StorageError, StoreFile, StoreRule};
use crate::domain::reporting::bookmark::{Bookmark, BOOKMARK_LIMIT, NAME_POLICY};
use serde::{Deserialize, Serialize};
use std::{io, path::Path};

const FILE_LIMIT: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BookmarkArchive {
    version: u32,
    pub next_id: u64,
    pub next_session: u64,
    pub entries: Vec<Bookmark>,
}

impl Default for BookmarkArchive {
    fn default() -> Self {
        Self {
            version: 1,
            next_id: 1,
            next_session: 1,
            entries: Vec::new(),
        }
    }
}

impl BookmarkArchive {
    fn validate(&self) -> Result<(), StorageError> {
        let mut ids = std::collections::HashSet::new();
        if self.version != 1
            || self.next_id == 0
            || self.next_session == 0
            || self.entries.len() > BOOKMARK_LIMIT
            || self.entries.iter().any(|entry| {
                !ids.insert(entry.id)
                    || entry.id == 0
                    || entry.id >= self.next_id
                    || entry.session_id == 0
                    || entry.session_id >= self.next_session
                    || NAME_POLICY.admit(&entry.name).is_none()
            })
        {
            return Err(StorageError::rejected(
                StoreFile::Bookmarks,
                StoreRule::UnsupportedBookmarkArchive,
            ));
        }
        Ok(())
    }
}

fn decode(read: io::Result<String>) -> Result<BookmarkArchive, StorageError> {
    let raw = match read {
        Ok(raw) => raw,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(BookmarkArchive::default())
        }
        Err(error) => return Err(StorageError::io(StoreFile::Bookmarks, error)),
    };
    let archive: BookmarkArchive = serde_json::from_str(&raw).for_file(StoreFile::Bookmarks)?;
    archive.validate()?;
    Ok(archive)
}

pub(crate) fn read(path: &Path) -> Result<BookmarkArchive, StorageError> {
    decode(super::small_file::read_to_string(path, FILE_LIMIT))
}

/// An encoded archive that exceeds [`FILE_LIMIT`].
///
/// The read uses the shared byte-limit error. A write that would pass that
/// read and still be too big keeps this sentence.
fn bookmark_too_large(bytes: &[u8]) -> Result<(), StorageError> {
    if bytes.len() > FILE_LIMIT {
        Err(StorageError::rejected(
            StoreFile::Bookmarks,
            StoreRule::BookmarkTooLarge,
        ))
    } else {
        Ok(())
    }
}

pub(crate) fn write(path: &Path, archive: &BookmarkArchive) -> Result<(), StorageError> {
    archive.validate()?;
    // Refuse a corrupt or newer-format file even if it changed after startup.
    super::store::transact(
        super::store::Transaction {
            path,
            file: StoreFile::Bookmarks,
            limit: FILE_LIMIT,
        },
        decode,
        |_| Ok(()),
        |_| serde_json::to_vec_pretty(archive).for_file(StoreFile::Bookmarks),
        bookmark_too_large,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::test_support::TempDir;
    #[test]
    fn bookmark_archive_preserves_counters_and_refuses_corruption_and_unknown_versions() {
        let dir = TempDir::new("bookmarks");
        let path = dir.path().join("bookmarks.json");
        assert!(read(&path).unwrap().entries.is_empty());
        let mut archive = BookmarkArchive {
            next_id: 4,
            next_session: 7,
            ..Default::default()
        };
        write(&path, &archive).unwrap();
        assert_eq!(read(&path).unwrap().next_id, 4);
        assert_eq!(read(&path).unwrap().next_session, 7);
        archive.version = 2;
        assert!(write(&path, &archive).is_err());
        assert_eq!(read(&path).unwrap().next_id, 4);
        std::fs::write(&path, "{broken").unwrap();
        assert!(read(&path).is_err());
        assert!(write(&path, &BookmarkArchive::default()).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{broken");
        std::fs::write(
            &path,
            r#"{"version":2,"next_id":1,"next_session":1,"entries":[]}"#,
        )
        .unwrap();
        assert!(read(&path).is_err());
        assert!(write(&path, &BookmarkArchive::default()).is_err());
    }

    #[test]
    fn a_bookmark_write_while_another_process_holds_its_lock_is_busy_and_writes_nothing() {
        let dir = TempDir::new("bookmarks-busy");
        let path = dir.path().join("bookmarks.json");
        write(&path, &BookmarkArchive::default()).unwrap();
        let before = std::fs::read(&path).unwrap();
        let other_process = crate::storage::lock::lock_store(&path).unwrap();
        let changed = BookmarkArchive {
            next_id: 2,
            ..Default::default()
        };

        let refused = write(&path, &changed).unwrap_err();

        assert!(refused.is_busy());
        assert_eq!(std::fs::read(&path).unwrap(), before);
        drop(other_process);
        write(&path, &changed).unwrap();
    }

    #[test]
    fn bookmark_fixture_round_trips() {
        let fixture = include_str!("fixtures/bookmarks.json");
        crate::storage::golden::json_round_trip::<BookmarkArchive>(fixture);
        serde_json::from_str::<BookmarkArchive>(fixture)
            .unwrap()
            .validate()
            .unwrap();
    }
}

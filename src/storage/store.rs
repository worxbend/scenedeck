//! One lock, read, verify, encode, cap check and atomic replace.
//!
//! A check that runs before the lock can approve a file another process then
//! replaces. The lock is therefore first, and it stays held until the
//! replacement returns.

use std::io;
use std::path::Path;

use serde::de::DeserializeOwned;

use super::error::{ForFile, StorageError, StoreFile};

/// The file a [`transact`] locks, and the byte cap of the read under that lock.
pub(crate) struct Transaction<'a> {
    pub(crate) path: &'a Path,
    pub(crate) file: StoreFile,
    pub(crate) limit: usize,
}

/// Lock `target`, read it, and replace it with the bytes the caller builds.
///
/// `read_or_default` sees [`io::ErrorKind::NotFound`] when the file is missing
/// and turns that into the store's empty value, or refuses a file this build
/// must not overwrite. `mutate` then edits that value. `encode` produces the
/// replacement, and `cap` can refuse those bytes without touching the file.
pub(crate) fn transact<T, U, R, M, E, C>(
    target: Transaction<'_>,
    read_or_default: R,
    mutate: M,
    encode: E,
    cap: C,
) -> Result<(), StorageError>
where
    R: FnOnce(io::Result<String>) -> Result<T, StorageError>,
    M: FnOnce(T) -> Result<U, StorageError>,
    E: FnOnce(&U) -> Result<Vec<u8>, StorageError>,
    C: FnOnce(&[u8]) -> Result<(), StorageError>,
{
    let _lock = super::lock::lock_store(target.path).for_file(target.file)?;
    let current = super::small_file::read_to_string(target.path, target.limit);
    let loaded = read_or_default(current)?;
    let value = mutate(loaded)?;
    let bytes = encode(&value)?;
    replace(target.path, target.file, &bytes, cap)
}

/// `NotFound` is `T::default()`. Any other read error, bad JSON, or a failed
/// `validate` refuses `file`.
pub(crate) fn decode_or_default<T, V>(
    file: StoreFile,
    read: io::Result<String>,
    validate: V,
) -> Result<T, StorageError>
where
    T: Default + DeserializeOwned,
    V: FnOnce(&T) -> Result<(), StorageError>,
{
    let raw = match read {
        Ok(raw) => raw,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(T::default()),
        Err(error) => return Err(StorageError::io(file, error)),
    };
    let value = serde_json::from_str(&raw).for_file(file)?;
    validate(&value)?;
    Ok(value)
}

/// Refuse `bytes` when they exceed `limit`.
///
/// The error is the shared byte-limit failure. A store with its own sentence
/// passes a different `cap` to [`transact`].
pub(crate) fn fits(file: StoreFile, limit: usize, bytes: &[u8]) -> Result<(), StorageError> {
    super::small_file::check_size(bytes.len() as u64, limit).for_file(file)
}

/// Cap-check `bytes` and replace `path`.
///
/// Does not lock. [`transact`] holds the lock across this call. Creating a
/// show workspace holds it too, and a second lock in this process is Busy,
/// so that path cannot call [`transact`].
pub(crate) fn replace(
    path: &Path,
    file: StoreFile,
    bytes: &[u8],
    cap: impl FnOnce(&[u8]) -> Result<(), StorageError>,
) -> Result<(), StorageError> {
    cap(bytes)?;
    super::atomic::write(path, bytes).for_file(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::test_support::TempDir;

    #[test]
    fn a_refused_verify_or_cap_leaves_the_previous_bytes() {
        let dir = TempDir::new("store-transact");
        let path = dir.path().join("notes.json");
        let target = || Transaction {
            path: &path,
            file: StoreFile::Bookmarks,
            limit: 8,
        };
        let keep = |bytes: &[u8]| fits(StoreFile::Bookmarks, 8, bytes);

        transact(
            target(),
            |_| Ok(()),
            Ok,
            |_| Ok(b"{\"ok\":1}".to_vec()),
            keep,
        )
        .unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"{\"ok\":1}");

        std::fs::write(&path, b"corrupt").unwrap();
        let refused = transact(
            target(),
            |read| {
                let text = read.map_err(|error| StorageError::io(StoreFile::Bookmarks, error))?;
                if text == "{\"ok\":1}" {
                    Ok(())
                } else {
                    Err(StorageError::io(
                        StoreFile::Bookmarks,
                        io::Error::new(io::ErrorKind::InvalidData, "corrupt"),
                    ))
                }
            },
            Ok,
            |_| Ok(b"{\"ok\":2}".to_vec()),
            keep,
        );
        assert!(refused.is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"corrupt");

        std::fs::write(&path, b"{\"ok\":1}").unwrap();
        let oversize = transact(
            target(),
            |_| Ok(()),
            Ok,
            |_| Ok(b"0123456789".to_vec()),
            keep,
        );
        assert!(oversize.is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"{\"ok\":1}");
    }
}

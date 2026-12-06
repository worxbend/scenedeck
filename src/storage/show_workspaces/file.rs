//! Bytes of `show-workspaces.json`. The document shape lives in `store`.

use std::io;
use std::path::Path;

use super::store::{validate, WorkspaceStore};
use crate::storage::error::{ForFile, StorageError, StoreFile};
use crate::storage::small_file::WORKSPACE_STORE_LIMIT;

pub(super) fn decode_store(read: io::Result<String>) -> Result<WorkspaceStore, StorageError> {
    let raw = match read {
        Ok(raw) => raw,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(WorkspaceStore::default())
        }
        Err(error) => return Err(StorageError::io(StoreFile::ShowWorkspaces, error)),
    };
    let store: WorkspaceStore = serde_json::from_str(&raw).for_file(StoreFile::ShowWorkspaces)?;
    validate(&store)?;
    Ok(store)
}

pub(super) fn read_store(path: &Path) -> Result<WorkspaceStore, StorageError> {
    decode_store(crate::storage::small_file::read_to_string(
        path,
        WORKSPACE_STORE_LIMIT,
    ))
}

pub(super) fn encode_store(store: &WorkspaceStore) -> Result<Vec<u8>, StorageError> {
    validate(store)?;
    serde_json::to_vec_pretty(store).for_file(StoreFile::ShowWorkspaces)
}

pub(super) fn workspace_cap(bytes: &[u8]) -> Result<(), StorageError> {
    crate::storage::store::fits(StoreFile::ShowWorkspaces, WORKSPACE_STORE_LIMIT, bytes)
}

pub(super) fn write_store(path: &Path, store: &WorkspaceStore) -> Result<(), StorageError> {
    let raw = encode_store(store)?;
    // No lock: `load_or_create` already holds it, and a second lock in this
    // process is Busy.
    crate::storage::store::replace(path, StoreFile::ShowWorkspaces, &raw, workspace_cap)
}

//! Replace `config.json` under the store lock.

use std::io;
use std::path::Path;

use super::{AppConfig, CURRENT_VERSION};
use crate::storage::error::{ForFile, StorageError, StoreFile};
use crate::storage::schema_version;

pub fn write_config(config: &AppConfig) -> Result<(), StorageError> {
    write_config_to_path(&crate::storage::xdg::config_path(), config)
}

/// Replace the config at `path` with `config`.
///
/// Refused with `io::ErrorKind::Unsupported` when either side comes from a
/// newer build, because this build would write back only the fields it knows.
/// Refused as [`StorageError::is_busy`] while another process holds the store
/// lock, and refused while the file on disk does not parse, so a defaults-based
/// save never destroys it.
pub fn write_config_to_path(path: &Path, config: &AppConfig) -> Result<(), StorageError> {
    if config.version > CURRENT_VERSION {
        return Err(StorageError::io(
            StoreFile::Config,
            schema_version::refuse_newer(path, config.version, CURRENT_VERSION),
        ));
    }
    crate::storage::store::transact(
        crate::storage::store::Transaction {
            path,
            file: StoreFile::Config,
            limit: crate::storage::small_file::CONFIG_LIMIT,
        },
        |read| ensure_replaceable(path, read),
        |_| {
            // Materialize profiles at the ordered write boundary. Reconnecting
            // must not discover an empty list and trigger a migration write
            // outside the UI lane.
            let mut persisted = config.clone();
            persisted.normalize_connections();
            Ok(persisted)
        },
        |persisted| {
            serde_json::to_string_pretty(persisted)
                .for_file(StoreFile::Config)
                .map(String::into_bytes)
        },
        |bytes| {
            crate::storage::store::fits(
                StoreFile::Config,
                crate::storage::small_file::CONFIG_LIMIT,
                bytes,
            )
        },
    )
}

/// Fail unless `read` is a missing file or a config this build can rewrite
/// without loss.
///
/// `read` is the open already done under the store lock. A second open could
/// approve a file that changed between the two reads. If preserving an invalid
/// startup file failed, a defaults-based save must not destroy it either.
fn ensure_replaceable(path: &Path, read: io::Result<String>) -> Result<(), StorageError> {
    match read {
        Ok(raw) => {
            if let Some(version) = schema_version::newer_version(&raw, CURRENT_VERSION) {
                return Err(StorageError::io(
                    StoreFile::Config,
                    schema_version::refuse_newer(path, version, CURRENT_VERSION),
                ));
            }
            serde_json::from_str::<AppConfig>(&raw).for_file(StoreFile::Config)?;
            Ok(())
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(StorageError::io(StoreFile::Config, error)),
    }
}

//! `registry.json` and a YAML export of the same curation.

use std::io;
use std::path::Path;

use serde::Serialize;

use super::dto::SceneRegistry;
use super::import;
use super::REGISTRY_FILE_VERSION;
use crate::storage::error::{ForFile, ShowCurationLoadError, StorageError, StoreFile};
use crate::storage::{schema_version, xdg};

/// `registry.json` as written: the schema version, then the registry.
#[derive(Serialize)]
struct RegistryFile<'a> {
    version: u32,
    #[serde(flatten)]
    registry: &'a SceneRegistry,
}

/// Read registry from the XDG config directory.
///
/// A missing file reads as defaults. An unreadable one is an error: silently
/// replacing hand-edited curation with defaults would look like lost work.
pub fn read_registry() -> Result<SceneRegistry, StorageError> {
    read_registry_from_path(&xdg::registry_path())
}

/// Read registry JSON from an explicit path.
///
/// A file from a newer build reads as far as this build understands it;
/// `write_registry_to_path` refuses to replace it.
pub fn read_registry_from_path(path: &Path) -> Result<SceneRegistry, StorageError> {
    match read_registry_text(path)? {
        Some(raw) => parse_registry(path, &raw),
        None => Ok(SceneRegistry::default()),
    }
}

/// The text of the registry file, or `None` when there is no file yet.
fn read_registry_text(path: &Path) -> Result<Option<String>, StorageError> {
    match crate::storage::small_file::read_to_string(
        path,
        crate::storage::small_file::REGISTRY_LIMIT,
    ) {
        Ok(raw) => Ok(Some(raw)),
        Err(source) if source.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(StorageError::show_curation(ShowCurationLoadError::Read {
            path: path.to_path_buf(),
            source,
        })),
    }
}

fn parse_registry(path: &Path, raw: &str) -> Result<SceneRegistry, StorageError> {
    serde_json::from_str(raw).map_err(|source| {
        StorageError::show_curation(ShowCurationLoadError::Parse {
            path: path.to_path_buf(),
            source,
        })
    })
}

/// Pretty-print registry JSON to an explicit path, creating parents as needed.
///
/// Refused with `io::ErrorKind::Unsupported` over a file from a newer build,
/// because this build would write back only the fields it knows. Refused as
/// [`StorageError::is_busy`] while another process holds the store lock, and
/// refused while the file on disk does not parse.
pub fn write_registry_to_path(path: &Path, registry: &SceneRegistry) -> Result<(), StorageError> {
    crate::storage::store::transact(
        crate::storage::store::Transaction {
            path,
            file: StoreFile::ShowCuration,
            limit: crate::storage::small_file::REGISTRY_LIMIT,
        },
        |read| ensure_replaceable(path, read),
        Ok,
        |_| {
            let file = RegistryFile {
                version: REGISTRY_FILE_VERSION,
                registry,
            };
            // Whole-file replacement: an interrupted write leaves the old
            // file, never a half-written one that no longer parses.
            serde_json::to_string_pretty(&file)
                .for_file(StoreFile::ShowCuration)
                .map(String::into_bytes)
        },
        |bytes| {
            crate::storage::store::fits(
                StoreFile::ShowCuration,
                crate::storage::small_file::REGISTRY_LIMIT,
                bytes,
            )
        },
    )
}

/// Fail unless `read` is a missing file or a registry this build can rewrite
/// without loss.
///
/// `read` is the open already done under the store lock. A second open could
/// approve a file that changed between the two reads. Every JSON write,
/// including imports and whole-cache snapshots, refuses to destroy an
/// unreadable original. Missing files still initialize normally.
fn ensure_replaceable(path: &Path, read: io::Result<String>) -> Result<(), StorageError> {
    let raw = match read {
        Ok(raw) => raw,
        Err(source) if source.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(source) => {
            return Err(StorageError::show_curation(ShowCurationLoadError::Read {
                path: path.to_path_buf(),
                source,
            }));
        }
    };
    if let Some(version) = schema_version::newer_version(&raw, REGISTRY_FILE_VERSION) {
        return Err(StorageError::io(
            StoreFile::ShowCuration,
            schema_version::refuse_newer(path, version, REGISTRY_FILE_VERSION),
        ));
    }
    parse_registry(path, &raw)?;
    Ok(())
}

/// Read a YAML registry export from an explicit path.
pub fn read_registry_yaml_from_path(path: &Path) -> io::Result<SceneRegistry> {
    let raw =
        crate::storage::small_file::read_to_string(path, crate::storage::small_file::YAML_LIMIT)?;
    let mut registry = import::parse_import(&raw)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    // YAML is portable named intent. Identities from another connection must
    // never redirect it or revive detached conflicts in this workspace.
    registry.scene_uuids.clear();
    for retained in &mut registry.retained_scenes {
        retained.uuid = None;
    }
    // Keep stable identities as evidence, but never activate imported key
    // bindings automatically in another production. Users review/rebind them.
    registry.action_bindings.disable_all();
    registry.quick_actions.disable_all();
    for rule in &mut registry.audio_alerts {
        rule.enabled = false;
    }
    Ok(registry)
}

/// Write a YAML registry export to an explicit path, creating parents as needed.
pub fn write_registry_yaml_to_path(path: &Path, registry: &SceneRegistry) -> io::Result<()> {
    let raw = serde_saphyr::to_string(registry)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    crate::storage::small_file::check_size(
        raw.len() as u64,
        crate::storage::small_file::YAML_LIMIT,
    )?;
    // An export is usually someone's backup; a half-written one is worse than
    // no backup, because it looks like a backup.
    crate::storage::atomic::write(path, raw.as_bytes())
}

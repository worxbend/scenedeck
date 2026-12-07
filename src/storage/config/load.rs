//! Read `config.json` without writing it. Startup is the one caller that
//! moves an unparsable file aside.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::migrate::apply_migrations;
use super::{AppConfig, CURRENT_VERSION};
use crate::storage::{schema_version, xdg};

#[derive(Debug)]
pub struct LoadedConfig {
    pub config: AppConfig,
    pub startup_notice: Option<ConfigStartupNotice>,
    /// Disk work the read found necessary but left undone, so a read never
    /// writes or renames the file.
    pub pending_repair: Option<PendingRepair>,
}

/// A change to the config file that only startup performs.
///
/// The controller reads the config again on every connect, off the ordered
/// config lane. A write or rename from there could race a Settings save, or
/// move away a hand edit made while the app runs.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum PendingRepair {
    /// Migrations changed the loaded config; saving it records them.
    WriteMigrated,
    /// The file does not parse; it has to move aside before any save of the
    /// defaults lands on it.
    PreserveUnparsable,
}

#[derive(Debug, Clone)]
pub enum ConfigStartupNotice {
    FirstLaunch,
    /// The file could not be read. The cause is the filesystem error.
    ReadFailed(Arc<io::Error>),
    /// The file is a symbolic link. Config files are opened with O_NOFOLLOW,
    /// so the link is never read through and every save over it is refused.
    Symlinked,
    /// The file exists but is not valid JSON. `backup` is where startup moved
    /// the original, when it could be moved at all.
    ParseFailed {
        source: Arc<serde_json::Error>,
        backup: Option<PathBuf>,
    },
    /// The file was written by a newer build. It is loaded as far as this
    /// build understands it, and never written back.
    NewerVersion {
        version: u32,
    },
}

// `io::Error` and `serde_json::Error` are not `Eq`. Callers compare the kind
// and the error text, which is what the notice carries.
impl PartialEq for ConfigStartupNotice {
    fn eq(&self, other: &Self) -> bool {
        match self {
            Self::FirstLaunch => match other {
                Self::FirstLaunch => true,
                Self::ReadFailed(_)
                | Self::Symlinked
                | Self::ParseFailed { .. }
                | Self::NewerVersion { .. } => false,
            },
            Self::Symlinked => match other {
                Self::Symlinked => true,
                Self::FirstLaunch
                | Self::ReadFailed(_)
                | Self::ParseFailed { .. }
                | Self::NewerVersion { .. } => false,
            },
            Self::NewerVersion { version } => match other {
                Self::NewerVersion {
                    version: other_version,
                } => version == other_version,
                Self::FirstLaunch
                | Self::ReadFailed(_)
                | Self::Symlinked
                | Self::ParseFailed { .. } => false,
            },
            Self::ReadFailed(error) => match other {
                Self::ReadFailed(other_error) => {
                    error.kind() == other_error.kind()
                        && error.to_string() == other_error.to_string()
                }
                Self::FirstLaunch
                | Self::Symlinked
                | Self::ParseFailed { .. }
                | Self::NewerVersion { .. } => false,
            },
            Self::ParseFailed { source, backup } => match other {
                Self::ParseFailed {
                    source: other_source,
                    backup: other_backup,
                } => source.to_string() == other_source.to_string() && backup == other_backup,
                Self::FirstLaunch
                | Self::ReadFailed(_)
                | Self::Symlinked
                | Self::NewerVersion { .. } => false,
            },
        }
    }
}

impl Eq for ConfigStartupNotice {}

pub fn read_config() -> LoadedConfig {
    read_config_from_path(&xdg::config_path())
}

/// Read the config without touching the file; see `PendingRepair` for the
/// disk work this leaves to startup.
pub fn read_config_from_path(path: &Path) -> LoadedConfig {
    match crate::storage::small_file::read_to_string(path, crate::storage::small_file::CONFIG_LIMIT)
    {
        Ok(raw) => match schema_version::newer_version(&raw, CURRENT_VERSION) {
            Some(version) => load_newer_config(&raw, version),
            None => load_supported_config(&raw),
        },
        Err(err) if err.kind() == io::ErrorKind::NotFound => LoadedConfig {
            config: AppConfig::default(),
            startup_notice: Some(ConfigStartupNotice::FirstLaunch),
            pending_repair: None,
        },
        Err(err) if crate::storage::small_file::is_symlink_refusal(path, &err) => LoadedConfig {
            config: AppConfig::default(),
            startup_notice: Some(ConfigStartupNotice::Symlinked),
            pending_repair: None,
        },
        Err(err) => LoadedConfig {
            config: AppConfig::default(),
            startup_notice: Some(ConfigStartupNotice::ReadFailed(Arc::new(err))),
            pending_repair: None,
        },
    }
}

pub fn read_startup_config() -> LoadedConfig {
    read_startup_config_from_path(&xdg::config_path())
}

/// Read the config once at startup and move an unparsable file aside.
///
/// This runs before the GTK loop exists, so no config save of this process
/// can be queued yet. The migration write stays pending: the GTK side
/// performs it through the ordered config lane, where a failure blocks Close
/// instead of vanishing.
pub(super) fn read_startup_config_from_path(path: &Path) -> LoadedConfig {
    let loaded = read_config_from_path(path);
    if loaded.pending_repair != Some(PendingRepair::PreserveUnparsable) {
        return loaded;
    }
    preserve_if_still_unparsable(path, loaded)
}

/// Move the config aside under the store lock, if it still does not parse.
///
/// Another SceneDeck process can start at the same time, move the same bad
/// file aside and save a valid config before this one gets here. Renaming
/// on the strength of `unlocked`, the earlier read, would then move that
/// valid config over the other process's backup. So the decision rests on a
/// read made while the lock is held, and that read is what startup loads.
/// The one exception is a file that has gone: the other process moved it
/// aside and has not saved yet. This process still met an unparsable file,
/// so it keeps that notice rather than greeting a first launch.
///
/// A busy or failed lock leaves the file in place with no backup. Saves of
/// the defaults stay refused while the file does not parse, so the
/// original survives either way.
pub(super) fn preserve_if_still_unparsable(
    path: &Path,
    mut unlocked: LoadedConfig,
) -> LoadedConfig {
    unlocked.pending_repair = None;
    let _lock = match crate::storage::lock::lock_store(path) {
        Ok(lock) => lock,
        Err(error) => {
            tracing::warn!(%error, "could not lock the unparsable config to move it aside");
            return unlocked;
        }
    };
    let mut loaded = read_config_from_path(path);
    if loaded.startup_notice == Some(ConfigStartupNotice::FirstLaunch) {
        return unlocked;
    }
    if loaded.pending_repair != Some(PendingRepair::PreserveUnparsable) {
        return loaded;
    }
    loaded.pending_repair = None;
    if let Some(ConfigStartupNotice::ParseFailed { backup, .. }) = &mut loaded.startup_notice {
        *backup = preserve_unparsable_config(path);
    }
    loaded
}

fn load_supported_config(raw: &str) -> LoadedConfig {
    match serde_json::from_str::<AppConfig>(raw) {
        Ok(mut config) => {
            let migrated = apply_migrations(&mut config);
            LoadedConfig {
                config,
                startup_notice: None,
                pending_repair: migrated.then_some(PendingRepair::WriteMigrated),
            }
        }
        Err(err) => LoadedConfig {
            config: AppConfig::default(),
            startup_notice: Some(ConfigStartupNotice::ParseFailed {
                source: Arc::new(err),
                backup: None,
            }),
            pending_repair: Some(PendingRepair::PreserveUnparsable),
        },
    }
}

/// Use a config from a newer build as far as it parses, and leave the file
/// alone.
///
/// Migrating it, or moving it aside when it does not parse, would cost the
/// fields this build cannot see; `write_config_to_path` refuses it for the
/// same reason. An unparsable newer file still loads defaults, so the
/// controller refuses it like any other unparsable config.
fn load_newer_config(raw: &str, version: u32) -> LoadedConfig {
    tracing::warn!(
        version,
        supported = CURRENT_VERSION,
        "config is newer than this build supports; reading it without saving"
    );
    match serde_json::from_str::<AppConfig>(raw) {
        Ok(config) => LoadedConfig {
            config,
            startup_notice: Some(ConfigStartupNotice::NewerVersion { version }),
            pending_repair: None,
        },
        Err(err) => LoadedConfig {
            config: AppConfig::default(),
            startup_notice: Some(ConfigStartupNotice::ParseFailed {
                source: Arc::new(serde_json::Error::io(io::Error::other(format!(
                    "schema version {version}: {err}"
                )))),
                backup: None,
            }),
            pending_repair: None,
        },
    }
}

/// Move an unparsable config aside so the next save does not destroy it.
///
/// A config that will not parse is replaced in memory by defaults, and the
/// next write — any switch on the Settings page, a mixer change, or the
/// first-run dialog recording that it has been shown — persists those defaults
/// straight over the file. One stray comma in a hand edit would otherwise cost
/// the user every setting they had.
///
/// The registry loader already takes this position for its own file, refusing
/// to coerce a bad load into an empty registry; this brings the config in
/// line, by keeping the original rather than by refusing to save.
///
/// Returns where the original went, or `None` if it could not be moved — in
/// which case the app still starts on defaults, because refusing to start
/// helps nobody.
///
/// A second bad launch overwrites the previous backup. That is deliberate:
/// the interesting file is the one the user last edited, and a directory
/// slowly filling with timestamped copies of a broken config is its own
/// problem.
fn preserve_unparsable_config(path: &Path) -> Option<PathBuf> {
    let backup = path.with_extension("json.invalid");
    match std::fs::rename(path, &backup) {
        Ok(()) => {
            tracing::warn!(
                original = %path.display(),
                backup = %backup.display(),
                "config could not be parsed; kept the original and started on defaults"
            );
            Some(backup)
        }
        Err(error) => {
            tracing::warn!(%error, "could not preserve the unparsable config");
            None
        }
    }
}

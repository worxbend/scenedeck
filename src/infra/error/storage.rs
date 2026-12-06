//! A failed local store operation.
//!
//! `file` names the store. `kind` says what failed. A filesystem failure keeps
//! its [`std::io::Error`], so the [`std::io::ErrorKind`] is still available.
//! There is no string catch-all: the sentence an operator already sees is the
//! display of a closed kind.

use std::error::Error;
use std::fmt;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use thiserror::Error as ThisError;

/// English sentence for a symlinked `config.json`.
///
/// Logs and `Display` stay in English. Presentation owns the translation.
const SYMLINKED_CONFIG: &str = "config.json is a symbolic link. SceneDeck does not follow symbolic links, so defaults were loaded and changes will not be saved. Replace the link with a regular file to keep your settings.";

/// Which local store failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreFile {
    /// `config.json`.
    Config,
    /// The legacy `registry.json` file. The glossary name is show curation.
    ShowCuration,
    /// `show-workspaces.json`.
    ShowWorkspaces,
    /// The bookmark archive.
    Bookmarks,
    /// The session-report history.
    SessionHistory,
}

/// A rule a store enforces after the file has been read.
///
/// Each sentence is the text operators already see for that refusal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreRule {
    /// The bookmark file's version or entries break the archive rules.
    UnsupportedBookmarkArchive,
    /// A bookmark write would exceed the archive byte cap.
    BookmarkTooLarge,
    /// The history file's version or length breaks the archive rules.
    UnsupportedSessionHistory,
    /// One stored report breaks the history rules.
    InvalidSessionReport,
    /// Two reports share an id but not an identity.
    SessionIdentityCollision,
    /// The show-workspace file's version or keys break the store rules.
    UnsupportedShowWorkspaceStore,
}

impl StoreRule {
    fn sentence(self) -> &'static str {
        match self {
            Self::UnsupportedBookmarkArchive => "Invalid or unsupported bookmark archive",
            Self::BookmarkTooLarge => "Bookmark archive exceeds file size limit",
            Self::UnsupportedSessionHistory => "Invalid or unsupported session history",
            Self::InvalidSessionReport => "Invalid session report in history",
            Self::SessionIdentityCollision => {
                "Session identity collision; history was not replaced"
            }
            Self::UnsupportedShowWorkspaceStore => "unsupported or invalid show workspace store",
        }
    }
}

impl fmt::Display for StoreRule {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.sentence())
    }
}

/// Why the store operation failed.
#[derive(Debug, Clone)]
pub enum StorageErrorKind {
    /// Filesystem failure, including a busy lock and a newer-schema refusal.
    Io(Arc<io::Error>),
    /// JSON this build could not encode or decode.
    Json(Arc<serde_json::Error>),
    /// The selected show workspace is not in the store.
    Missing,
    /// The file was read, but it breaks this store's rules.
    Rejected(StoreRule),
    /// A compare-and-swap found a newer copy of the session history.
    Conflict,
    /// The show-curation file could not be read or parsed.
    ShowCuration(Arc<ShowCurationLoadError>),
    /// `config.json` is a symlink, so it was not read.
    ///
    /// `Display` is the English startup sentence. Presentation translates it.
    Symlinked,
    /// A blocking store worker stopped before it returned.
    Worker(Arc<dyn Error + Send + Sync>),
}

/// Why a show-curation file could not be loaded.
///
/// The sentences still say "scene registry": that is the text operators
/// already see for `registry.json`.
#[derive(Debug, ThisError)]
pub enum ShowCurationLoadError {
    /// The file could not be read.
    #[error("failed to read scene registry at {path}: {source}")]
    Read {
        /// Path that failed to load.
        path: PathBuf,
        /// Underlying I/O failure.
        #[source]
        source: io::Error,
    },
    /// The file was readable but invalid JSON.
    #[error("failed to parse scene registry at {path}: {source}")]
    Parse {
        /// Path that failed to parse.
        path: PathBuf,
        /// Underlying JSON parse failure.
        #[source]
        source: serde_json::Error,
    },
}

/// A local JSON store failed.
#[derive(Debug, Clone)]
pub struct StorageError {
    /// The store that failed.
    ///
    /// The sentence stays the previous text, so the running app reads `kind`.
    #[cfg_attr(not(test), allow(dead_code))]
    pub file: StoreFile,
    /// What went wrong, with the filesystem kind kept on [`StorageErrorKind::Io`].
    pub kind: StorageErrorKind,
}

impl StorageError {
    /// A filesystem failure while touching `file`.
    pub(crate) fn io(file: StoreFile, error: io::Error) -> Self {
        Self::io_arc(file, Arc::new(error))
    }

    /// A filesystem failure whose [`io::Error`] is already shared.
    pub(crate) fn io_arc(file: StoreFile, error: Arc<io::Error>) -> Self {
        Self {
            file,
            kind: StorageErrorKind::Io(error),
        }
    }

    /// JSON this build could not encode or decode.
    pub(crate) fn json(file: StoreFile, error: serde_json::Error) -> Self {
        Self::json_arc(file, Arc::new(error))
    }

    /// A JSON failure whose error is already shared.
    pub(crate) fn json_arc(file: StoreFile, error: Arc<serde_json::Error>) -> Self {
        Self {
            file,
            kind: StorageErrorKind::Json(error),
        }
    }

    /// The selected show workspace is not in the store.
    pub(crate) fn missing_show_workspace() -> Self {
        Self {
            file: StoreFile::ShowWorkspaces,
            kind: StorageErrorKind::Missing,
        }
    }

    /// `file` was read, but `rule` rejected it.
    pub(crate) fn rejected(file: StoreFile, rule: StoreRule) -> Self {
        Self {
            file,
            kind: StorageErrorKind::Rejected(rule),
        }
    }

    /// Session history changed on disk between the read and the write.
    pub(crate) fn conflict(file: StoreFile) -> Self {
        Self {
            file,
            kind: StorageErrorKind::Conflict,
        }
    }

    /// The show-curation file could not be read or parsed.
    pub(crate) fn show_curation(error: ShowCurationLoadError) -> Self {
        Self {
            file: StoreFile::ShowCuration,
            kind: StorageErrorKind::ShowCuration(Arc::new(error)),
        }
    }

    /// `config.json` is a symlink, so the stored settings were not read.
    pub(crate) fn symlinked() -> Self {
        Self {
            file: StoreFile::Config,
            kind: StorageErrorKind::Symlinked,
        }
    }

    /// A blocking store worker stopped before it returned.
    pub(crate) fn worker(file: StoreFile, error: impl Error + Send + Sync + 'static) -> Self {
        Self {
            file,
            kind: StorageErrorKind::Worker(Arc::new(error)),
        }
    }

    /// The filesystem kind, when this failure is an [`io::Error`].
    #[cfg(test)]
    pub(crate) fn io_kind(&self) -> Option<io::ErrorKind> {
        match &self.kind {
            StorageErrorKind::Io(error) => Some(error.kind()),
            _ => None,
        }
    }
}

impl fmt::Display for StorageError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.kind {
            StorageErrorKind::Io(error) => write!(formatter, "{error}"),
            StorageErrorKind::Json(error) => write!(formatter, "{error}"),
            StorageErrorKind::Missing => formatter.write_str("show workspace is missing"),
            StorageErrorKind::Rejected(rule) => write!(formatter, "{rule}"),
            StorageErrorKind::Conflict => {
                formatter.write_str("Session history changed on disk; reload before retrying")
            }
            StorageErrorKind::ShowCuration(error) => write!(formatter, "{error}"),
            StorageErrorKind::Worker(error) => write!(formatter, "{error}"),
            StorageErrorKind::Symlinked => formatter.write_str(SYMLINKED_CONFIG),
        }
    }
}

impl Error for StorageError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match &self.kind {
            StorageErrorKind::Io(error) => Error::source(error.as_ref()),
            StorageErrorKind::Json(error) => Error::source(error.as_ref()),
            StorageErrorKind::ShowCuration(error) => Error::source(error.as_ref()),
            StorageErrorKind::Worker(error) => Error::source(error.as_ref()),
            StorageErrorKind::Missing
            | StorageErrorKind::Rejected(_)
            | StorageErrorKind::Conflict
            | StorageErrorKind::Symlinked => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct Boom;

    impl fmt::Display for Boom {
        fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("worker exploded")
        }
    }

    impl Error for Boom {}

    #[test]
    fn a_filesystem_failure_keeps_its_file_and_io_kind() {
        let stored = StorageError::io(
            StoreFile::Config,
            io::Error::new(io::ErrorKind::Unsupported, "newer schema"),
        );

        assert_eq!(stored.file, StoreFile::Config);
        assert_eq!(stored.io_kind(), Some(io::ErrorKind::Unsupported));
        assert_eq!(stored.to_string(), "newer schema");
    }

    #[test]
    fn a_missing_show_workspace_keeps_its_sentence() {
        let stored = StorageError::missing_show_workspace();

        assert_eq!(stored.file, StoreFile::ShowWorkspaces);
        assert_eq!(stored.to_string(), "show workspace is missing");
    }

    #[test]
    fn a_worker_failure_keeps_the_worker_sentence() {
        let stored = StorageError::worker(StoreFile::Config, Boom);

        assert_eq!(stored.to_string(), "worker exploded");
        assert!(matches!(stored.kind, StorageErrorKind::Worker(_)));
    }

    #[test]
    fn store_rules_keep_the_sentences_operators_already_see() {
        assert_eq!(
            StoreRule::UnsupportedBookmarkArchive.to_string(),
            "Invalid or unsupported bookmark archive"
        );
        assert_eq!(
            StoreRule::BookmarkTooLarge.to_string(),
            "Bookmark archive exceeds file size limit"
        );
        assert_eq!(
            StoreRule::UnsupportedSessionHistory.to_string(),
            "Invalid or unsupported session history"
        );
        assert_eq!(
            StoreRule::InvalidSessionReport.to_string(),
            "Invalid session report in history"
        );
        assert_eq!(
            StoreRule::SessionIdentityCollision.to_string(),
            "Session identity collision; history was not replaced"
        );
        assert_eq!(
            StoreRule::UnsupportedShowWorkspaceStore.to_string(),
            "unsupported or invalid show workspace store"
        );
    }

    #[test]
    fn a_show_curation_parse_failure_keeps_its_path_and_json_source() {
        let source = serde_json::from_str::<serde_json::Value>("{").unwrap_err();
        let json_message = source.to_string();
        let stored = StorageError::show_curation(ShowCurationLoadError::Parse {
            path: PathBuf::from("/tmp/registry.json"),
            source,
        });

        assert_eq!(
            stored.to_string(),
            format!("failed to parse scene registry at /tmp/registry.json: {json_message}")
        );
        assert_eq!(
            Error::source(&stored).map(ToString::to_string),
            Some(json_message)
        );
    }
}

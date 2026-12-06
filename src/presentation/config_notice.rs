//! Sentences for a config file startup could not keep as saved.
//!
//! Storage reports [`crate::storage::config::ConfigStartupNotice`]. This
//! layer cannot name storage, so the caller copies the notice into
//! [`ConfigNotice`] and asks it for the active locale.

use crate::fl;

use super::LocalizedLabel;
use crate::infra::i18n::LANGUAGE_LOADER;

/// What startup found in the config file, with any error text already taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ConfigNotice {
    /// No config file exists yet.
    FirstLaunch,
    /// The file could not be read. `detail` is the filesystem error.
    ReadFailed {
        /// The filesystem error, already rendered.
        detail: String,
    },
    /// The file is a symbolic link, so it was not read.
    Symlinked,
    /// The file is not valid JSON. `backup` is where startup moved it.
    ParseFailed {
        /// The JSON error, already rendered.
        detail: String,
        /// Where the unreadable file was kept, when it could be moved.
        backup: Option<String>,
    },
    /// A newer build wrote the file. It is loaded and never written back.
    NewerVersion {
        /// The settings version the file names.
        version: u32,
    },
}

impl LocalizedLabel for ConfigNotice {
    fn label(&self) -> String {
        match self {
            Self::FirstLaunch => fl!(LANGUAGE_LOADER, "config-first-launch"),
            Self::ReadFailed { detail } => fl!(
                LANGUAGE_LOADER,
                "config-read-failed",
                detail = detail.as_str()
            ),
            Self::Symlinked => fl!(LANGUAGE_LOADER, "config-symlinked"),
            Self::ParseFailed { detail, backup } => match backup {
                Some(backup) => fl!(
                    LANGUAGE_LOADER,
                    "config-parse-failed-backed-up",
                    detail = detail.as_str(),
                    path = backup.as_str()
                ),
                None => fl!(
                    LANGUAGE_LOADER,
                    "config-parse-failed",
                    detail = detail.as_str()
                ),
            },
            Self::NewerVersion { version } => fl!(
                LANGUAGE_LOADER,
                "config-newer-version",
                version = version.to_string()
            ),
        }
    }
}

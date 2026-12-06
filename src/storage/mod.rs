//! Persistence adapters for local files and desktop secrets.

pub(crate) mod atomic;
pub(crate) mod bookmarks;
pub(crate) mod config;
pub(crate) mod error;
pub(crate) mod lock;
pub(crate) mod registry;
pub(crate) mod report_export;
pub(crate) mod report_history;
pub(crate) mod schema_version;
pub(crate) mod secret;
pub(crate) mod show_workspaces;
pub(crate) mod small_file;
pub(crate) mod store;
pub(crate) mod xdg;

#[cfg(test)]
mod golden;
#[cfg(test)]
pub(crate) mod test_support;

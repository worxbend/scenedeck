//! Attaching a [`StoreFile`] to a filesystem or JSON failure.
//!
//! The error type lives in `infra` so `AppError` can wrap it. This module
//! names the store, which `infra` is not allowed to know, and recognizes a
//! lock held by another SceneDeck process.

use std::io;

pub(crate) use crate::infra::error::{
    ShowCurationLoadError, StorageError, StorageErrorKind, StoreFile, StoreRule,
};

/// Map a filesystem or JSON failure onto the store it belongs to.
pub(crate) trait ForFile<T> {
    /// Attach `file` and keep the original error as the cause.
    fn for_file(self, file: StoreFile) -> Result<T, StorageError>;
}

impl<T> ForFile<T> for Result<T, io::Error> {
    fn for_file(self, file: StoreFile) -> Result<T, StorageError> {
        self.map_err(|error| StorageError::io(file, error))
    }
}

impl<T> ForFile<T> for Result<T, serde_json::Error> {
    fn for_file(self, file: StoreFile) -> Result<T, StorageError> {
        self.map_err(|error| StorageError::json(file, error))
    }
}

impl StorageError {
    /// A config write a test refuses before any disk change.
    #[cfg(test)]
    pub(crate) fn denied_config_write(detail: &'static str) -> Self {
        Self::io(
            StoreFile::Config,
            std::io::Error::new(std::io::ErrorKind::PermissionDenied, detail),
        )
    }

    /// Whether `error` is a refused [`lock_store`](super::lock::lock_store).
    pub(crate) fn is_busy(&self) -> bool {
        match &self.kind {
            StorageErrorKind::Io(error) => super::lock::is_busy(error),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;

    #[test]
    fn a_plain_filesystem_error_is_not_busy_and_keeps_its_sentence() {
        let stored = StorageError::io(StoreFile::Config, io::Error::other("disk full"));

        assert!(matches!(stored.kind, StorageErrorKind::Io(_)));
        assert_eq!(stored.to_string(), "disk full");
        assert!(!stored.is_busy());
    }
}

//! Conversions from store failures into [`StorageError`](crate::infra::error::StorageError).
//!
//! The enum lives in `infra` so `AppError` can wrap it. This module adds the
//! conversions that name storage types, which `infra` is not allowed to import.

use std::io;
use std::sync::Arc;

pub(crate) use crate::infra::error::StorageError;

use super::registry::RegistryStorageError;
use crate::infra::error::RegistryLoadError;

impl From<io::Error> for StorageError {
    fn from(error: io::Error) -> Self {
        Self::Io(Arc::new(error))
    }
}

impl From<serde_json::Error> for StorageError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(Arc::new(error))
    }
}

impl From<&'static str> for StorageError {
    fn from(message: &'static str) -> Self {
        Self::Invalid(message)
    }
}

impl From<String> for StorageError {
    fn from(message: String) -> Self {
        Self::Message(Arc::from(message))
    }
}

impl From<RegistryStorageError> for StorageError {
    fn from(error: RegistryStorageError) -> Self {
        let load = match error {
            RegistryStorageError::Read { path, source } => RegistryLoadError::Read { path, source },
            RegistryStorageError::Parse { path, source } => {
                RegistryLoadError::Parse { path, source }
            }
        };
        Self::Registry(Arc::new(load))
    }
}

impl StorageError {
    /// Whether `error` is a refused [`lock_store`](super::lock::lock_store).
    pub(crate) fn is_busy(&self) -> bool {
        match self {
            Self::Io(error) => super::lock::is_busy(error),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn is_registry_parse(error: &StorageError) -> bool {
        matches!(
            error,
            StorageError::Registry(load)
                if matches!(load.as_ref(), RegistryLoadError::Parse { .. })
        )
    }

    #[test]
    fn a_registry_parse_failure_keeps_its_path_and_json_source() {
        let source = serde_json::from_str::<serde_json::Value>("{").unwrap_err();
        let original = RegistryStorageError::Parse {
            path: PathBuf::from("/tmp/registry.json"),
            source,
        };
        let expected = original.to_string();
        let stored = StorageError::from(original);

        assert!(is_registry_parse(&stored));
        assert_eq!(stored.to_string(), expected);
        assert!(expected.contains("/tmp/registry.json"), "{expected}");
        assert!(std::error::Error::source(&stored).is_some());
    }

    #[test]
    fn a_plain_filesystem_error_is_not_a_registry_parse() {
        let stored = StorageError::from(io::Error::other("disk full"));

        assert!(!is_registry_parse(&stored));
        assert_eq!(stored.to_string(), "disk full");
        assert!(!stored.is_busy());
    }
}

//! Explicit dependencies used by the application controller.
//!
//! The controller orchestrates OBS work but should not know how configuration
//! or secrets are persisted. These traits keep those boundary details
//! injectable without introducing a larger application framework.

use std::sync::Arc;

use crate::domain::connection::credential::{CredentialStore, ObsPassword};
use crate::domain::connection::id::ConnectionId;
use crate::infra::error::{AppError, StorageError, StoreFile};
use crate::storage::config::{read_config, AppConfig, ConfigStartupNotice, LoadedConfig};
use crate::storage::secret::ResilientCredentialStore;

pub trait AppConfigProvider: Send + Sync {
    fn load_config(&self) -> Result<AppConfig, AppError>;
}

#[derive(Clone)]
pub struct ControllerDependencies {
    config_provider: Arc<dyn AppConfigProvider>,
    credentials: Arc<dyn CredentialStore>,
}

impl ControllerDependencies {
    pub fn new(
        config_provider: Arc<dyn AppConfigProvider>,
        credentials: Arc<dyn CredentialStore>,
    ) -> Self {
        Self {
            config_provider,
            credentials,
        }
    }

    pub fn load_config(&self) -> Result<AppConfig, AppError> {
        self.config_provider.load_config()
    }

    pub fn obs_password(
        &self,
        connection_id: &ConnectionId,
    ) -> Result<Option<ObsPassword>, AppError> {
        self.credentials
            .read(connection_id)
            .map_err(AppError::credential)
    }

    /// The credential store the controller reads, for the Settings editor
    /// to write through: a password saved there is the one Connect reads.
    pub fn credentials(&self) -> Arc<dyn CredentialStore> {
        Arc::clone(&self.credentials)
    }
}

impl Default for ControllerDependencies {
    fn default() -> Self {
        Self::new(
            Arc::new(FileAppConfigProvider),
            Arc::new(ResilientCredentialStore::system()),
        )
    }
}

pub struct FileAppConfigProvider;

impl AppConfigProvider for FileAppConfigProvider {
    fn load_config(&self) -> Result<AppConfig, AppError> {
        stored_config(read_config())
    }
}

/// Defaults stand in for a config file that does not exist yet, never for one
/// that exists but could not be read or parsed: the operator's real settings
/// (OBS endpoint, audio filter) are still in that file. A newer file that
/// parsed is the operator's settings, so it is served.
fn stored_config(loaded: LoadedConfig) -> Result<AppConfig, AppError> {
    match loaded.startup_notice {
        None
        | Some(ConfigStartupNotice::FirstLaunch)
        | Some(ConfigStartupNotice::NewerVersion { .. }) => Ok(loaded.config),
        Some(ConfigStartupNotice::ReadFailed(error)) => Err(AppError::storage(
            StorageError::io_arc(StoreFile::Config, error),
        )),
        Some(ConfigStartupNotice::ParseFailed { source, .. }) => Err(AppError::storage(
            StorageError::json_arc(StoreFile::Config, source),
        )),
        Some(ConfigStartupNotice::Symlinked) => Err(AppError::storage(StorageError::symlinked())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controller::test_support::deps::StaticConfigProvider;
    use crate::domain::appearance::{preference::ThemePreference, theme::ThemeMode};
    use crate::infra::error::CredentialError;
    use crate::presentation::config_notice::ConfigNotice;
    use crate::presentation::LocalizedLabel;
    use crate::storage::config::{LiveConfig, ObsConfig};

    struct StaticCredentials(&'static str);

    impl CredentialStore for StaticCredentials {
        fn read(
            &self,
            connection_id: &ConnectionId,
        ) -> Result<Option<ObsPassword>, CredentialError> {
            assert_eq!(connection_id.as_str(), "studio");
            Ok(Some(ObsPassword::from(self.0)))
        }

        fn write(
            &self,
            _connection_id: &ConnectionId,
            _password: &ObsPassword,
        ) -> Result<(), CredentialError> {
            panic!("the controller never writes a password")
        }

        fn delete(&self, _connection_id: &ConnectionId) -> Result<(), CredentialError> {
            panic!("the controller never deletes a password")
        }
    }

    struct FailingCredentials;

    impl CredentialStore for FailingCredentials {
        fn read(
            &self,
            _connection_id: &ConnectionId,
        ) -> Result<Option<ObsPassword>, CredentialError> {
            Err(CredentialError::InvalidIdentity)
        }

        fn write(
            &self,
            _connection_id: &ConnectionId,
            _password: &ObsPassword,
        ) -> Result<(), CredentialError> {
            panic!("the controller never writes a password")
        }

        fn delete(&self, _connection_id: &ConnectionId) -> Result<(), CredentialError> {
            panic!("the controller never deletes a password")
        }
    }

    #[test]
    fn dependencies_delegate_to_injected_providers() {
        let config = AppConfig {
            connection_id: "studio".into(),
            version: 1,
            obs: ObsConfig {
                host: "192.0.2.10".to_string(),
                port: 4455,
            },
            live: LiveConfig {
                audio_inputs: vec!["Mic".to_string()],
                ..Default::default()
            },
            appearance: ThemePreference {
                mode: ThemeMode::Dark,
                ..ThemePreference::default()
            },
            ..AppConfig::default()
        };

        let credentials: Arc<dyn CredentialStore> = Arc::new(StaticCredentials("secret"));
        let dependencies = ControllerDependencies::new(
            Arc::new(StaticConfigProvider(config)),
            credentials.clone(),
        );

        let loaded = dependencies.load_config().unwrap();
        assert_eq!(loaded.obs.host, "192.0.2.10");
        let password = dependencies.obs_password(&loaded.connection_id).unwrap();
        assert_eq!(password.as_ref().map(ObsPassword::expose), Some("secret"));
        assert!(Arc::ptr_eq(&dependencies.credentials(), &credentials));
    }

    #[test]
    fn obs_password_wraps_a_credential_failure() {
        let dependencies = ControllerDependencies::new(
            Arc::new(StaticConfigProvider(AppConfig::default())),
            Arc::new(FailingCredentials),
        );

        let error = dependencies
            .obs_password(&"studio".into())
            .expect_err("a keyring failure must reach the controller");

        assert_eq!(
            error.to_string(),
            "Credential error: connection identity is empty"
        );
    }

    fn loaded(startup_notice: Option<ConfigStartupNotice>) -> LoadedConfig {
        LoadedConfig {
            config: AppConfig {
                connection_id: "studio".into(),
                ..AppConfig::default()
            },
            startup_notice,
            pending_repair: None,
        }
    }

    #[test]
    fn stored_config_serves_a_read_file_and_first_launch_defaults() {
        for notice in [
            None,
            Some(ConfigStartupNotice::FirstLaunch),
            Some(ConfigStartupNotice::NewerVersion { version: 999 }),
        ] {
            let config = stored_config(loaded(notice.clone()));

            assert!(
                matches!(&config, Ok(config) if config.connection_id.as_str() == "studio"),
                "{notice:?}: got {config:?}"
            );
        }
    }

    #[test]
    fn stored_config_refuses_an_unreadable_or_corrupt_file() {
        let denied = std::sync::Arc::new(std::io::Error::other("permission denied"));
        let parsed =
            std::sync::Arc::new(serde_json::from_str::<serde_json::Value>("{").unwrap_err());
        for (notice, detail) in [
            (
                ConfigStartupNotice::ReadFailed(std::sync::Arc::clone(&denied)),
                denied.to_string(),
            ),
            (
                ConfigStartupNotice::ParseFailed {
                    source: std::sync::Arc::clone(&parsed),
                    backup: None,
                },
                parsed.to_string(),
            ),
        ] {
            let config = stored_config(loaded(Some(notice)));

            assert!(
                matches!(&config, Err(AppError::Storage(found)) if found.to_string() == detail),
                "got {config:?}"
            );
        }
    }

    #[test]
    fn stored_config_refuses_a_symlinked_file_with_its_specific_message() {
        let config = stored_config(loaded(Some(ConfigStartupNotice::Symlinked)));

        assert!(
            matches!(
                &config,
                Err(AppError::Storage(found))
                    if found.to_string() == ConfigNotice::Symlinked.label()
            ),
            "got {config:?}"
        );
    }
}

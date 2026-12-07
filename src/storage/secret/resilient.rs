//! Prefer the desktop Secret Service, and keep a private file when it cannot run.
//!
//! A locked keyring is still the store: the file is not a way around an
//! unlock prompt. A missing or unactivatable service is not. A password saved
//! in the file moves into the secret service on the next successful write
//! there, and a delete that happened while the service was down stays deleted.

use super::local_file::LocalPasswordFile;
use super::KeyringCredentialStore;
use crate::domain::connection::credential::{CredentialHome, CredentialStore, ObsPassword};
use crate::domain::connection::id::ConnectionId;
use crate::infra::error::CredentialError;

pub(crate) struct ResilientCredentialStore<S> {
    secret: S,
    file: LocalPasswordFile,
}

impl<S> ResilientCredentialStore<S> {
    pub(in crate::storage::secret) fn new(secret: S, file: LocalPasswordFile) -> Self {
        Self { secret, file }
    }
}

impl ResilientCredentialStore<KeyringCredentialStore> {
    pub(crate) fn system() -> Self {
        Self::new(KeyringCredentialStore, LocalPasswordFile::in_config_dir())
    }
}

impl<S> CredentialStore for ResilientCredentialStore<S>
where
    S: CredentialStore,
{
    fn read(&self, connection_id: &ConnectionId) -> Result<Option<ObsPassword>, CredentialError> {
        self.read_with_home(connection_id)
            .map(|(password, _home)| password)
    }

    fn write(
        &self,
        connection_id: &ConnectionId,
        password: &ObsPassword,
    ) -> Result<(), CredentialError> {
        self.write_with_home(connection_id, password)
            .map(|_home| ())
    }

    fn delete(&self, connection_id: &ConnectionId) -> Result<(), CredentialError> {
        self.delete_with_home(connection_id).map(|_home| ())
    }

    fn read_with_home(
        &self,
        connection_id: &ConnectionId,
    ) -> Result<(Option<ObsPassword>, CredentialHome), CredentialError> {
        let mut file = self.file.lock()?;
        if let Some(password) = file.password(connection_id)? {
            return self.promote(connection_id, password, &mut file);
        }
        if file.is_forgotten(connection_id)? {
            return self.finish_forgotten(connection_id, &mut file);
        }
        match self.secret.read(connection_id) {
            Ok(password) => Ok((password, CredentialHome::SecretService)),
            Err(CredentialError::Unavailable(_)) => Ok((None, CredentialHome::LocalFile)),
            Err(error) => Err(error),
        }
    }

    fn write_with_home(
        &self,
        connection_id: &ConnectionId,
        password: &ObsPassword,
    ) -> Result<CredentialHome, CredentialError> {
        let mut file = self.file.lock()?;
        match self.secret.write(connection_id, password) {
            Ok(()) => {
                file.clear(connection_id)?;
                Ok(CredentialHome::SecretService)
            }
            Err(CredentialError::Unavailable(_)) => {
                file.remember(connection_id, password)?;
                Ok(CredentialHome::LocalFile)
            }
            Err(error) => Err(error),
        }
    }

    fn delete_with_home(
        &self,
        connection_id: &ConnectionId,
    ) -> Result<CredentialHome, CredentialError> {
        let mut file = self.file.lock()?;
        match self.secret.delete(connection_id) {
            Ok(()) => {
                file.clear(connection_id)?;
                Ok(CredentialHome::SecretService)
            }
            Err(CredentialError::Unavailable(_)) => {
                file.forget(connection_id)?;
                Ok(CredentialHome::LocalFile)
            }
            Err(error) => Err(error),
        }
    }
}

impl<S> ResilientCredentialStore<S>
where
    S: CredentialStore,
{
    fn promote(
        &self,
        connection_id: &ConnectionId,
        password: ObsPassword,
        file: &mut super::local_file::LoadedPasswords,
    ) -> Result<(Option<ObsPassword>, CredentialHome), CredentialError> {
        match self.secret.write(connection_id, &password) {
            Ok(()) => match file.clear(connection_id) {
                Ok(()) => Ok((Some(password), CredentialHome::SecretService)),
                Err(error) => {
                    tracing::warn!(
                        %error,
                        "copied the password into the secret service; the local file stayed"
                    );
                    Ok((Some(password), CredentialHome::LocalFile))
                }
            },
            Err(CredentialError::Unavailable(_)) | Err(CredentialError::Locked(_)) => {
                Ok((Some(password), CredentialHome::LocalFile))
            }
            Err(error) => {
                tracing::warn!(
                    %error,
                    "kept the local password file; the secret service refused the copy"
                );
                Ok((Some(password), CredentialHome::LocalFile))
            }
        }
    }

    fn finish_forgotten(
        &self,
        connection_id: &ConnectionId,
        file: &mut super::local_file::LoadedPasswords,
    ) -> Result<(Option<ObsPassword>, CredentialHome), CredentialError> {
        match self.secret.delete(connection_id) {
            Ok(()) => {
                file.clear(connection_id)?;
                Ok((None, CredentialHome::SecretService))
            }
            Err(CredentialError::Locked(_)) => Ok((None, CredentialHome::SecretService)),
            Err(CredentialError::Unavailable(_)) => Ok((None, CredentialHome::LocalFile)),
            Err(error) => Err(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::storage::test_support::TempDir;

    #[derive(Clone, Default)]
    struct MemorySecret {
        passwords: Arc<Mutex<HashMap<String, String>>>,
        failure: Arc<Mutex<Option<CredentialError>>>,
    }

    impl MemorySecret {
        fn fail(&self, error: CredentialError) {
            *self.failure.lock().unwrap() = Some(error);
        }

        fn available(&self) {
            *self.failure.lock().unwrap() = None;
        }
    }

    impl CredentialStore for MemorySecret {
        fn read(
            &self,
            connection_id: &ConnectionId,
        ) -> Result<Option<ObsPassword>, CredentialError> {
            self.blocked()?;
            Ok(self
                .passwords
                .lock()
                .unwrap()
                .get(connection_id.as_str())
                .cloned()
                .map(ObsPassword::from))
        }

        fn write(
            &self,
            connection_id: &ConnectionId,
            password: &ObsPassword,
        ) -> Result<(), CredentialError> {
            self.blocked()?;
            self.passwords.lock().unwrap().insert(
                connection_id.as_str().to_owned(),
                password.expose().to_owned(),
            );
            Ok(())
        }

        fn delete(&self, connection_id: &ConnectionId) -> Result<(), CredentialError> {
            self.blocked()?;
            self.passwords
                .lock()
                .unwrap()
                .remove(connection_id.as_str());
            Ok(())
        }
    }

    impl MemorySecret {
        fn blocked(&self) -> Result<(), CredentialError> {
            match self.failure.lock().unwrap().clone() {
                Some(error) => Err(error),
                None => Ok(()),
            }
        }
    }

    fn unavailable() -> CredentialError {
        CredentialError::Unavailable(Arc::from("the name is not activatable"))
    }

    fn locked() -> CredentialError {
        CredentialError::Locked(Arc::from("locked"))
    }

    fn store(secret: MemorySecret, dir: &TempDir) -> ResilientCredentialStore<MemorySecret> {
        ResilientCredentialStore::new(
            secret,
            LocalPasswordFile::at(dir.path().join("credentials.json")),
        )
    }

    #[test]
    fn a_missing_secret_service_makes_the_password_optional() {
        let dir = TempDir::new("credential-optional");
        let secret = MemorySecret::default();
        secret.fail(unavailable());
        let store = store(secret, &dir);

        let (password, home) = store.read_with_home(&"studio".into()).unwrap();

        assert!(password.is_none());
        assert_eq!(home, CredentialHome::LocalFile);
        assert!(store.read(&"studio".into()).unwrap().is_none());
    }

    #[test]
    fn a_missing_secret_service_keeps_the_password_in_a_private_file() {
        let dir = TempDir::new("credential-file-fallback");
        let secret = MemorySecret::default();
        secret.fail(unavailable());
        let store = store(secret.clone(), &dir);

        let home = store
            .write_with_home(&"studio".into(), &ObsPassword::from("studio-secret"))
            .unwrap();
        let (password, read_home) = store.read_with_home(&"studio".into()).unwrap();
        let mode = std::fs::metadata(dir.path().join("credentials.json"))
            .unwrap()
            .permissions()
            .mode();

        assert_eq!(home, CredentialHome::LocalFile);
        assert_eq!(read_home, CredentialHome::LocalFile);
        assert_eq!(password.unwrap().expose(), "studio-secret");
        assert_eq!(mode & 0o077, 0);
        assert!(secret.passwords.lock().unwrap().is_empty());
    }

    #[test]
    fn a_locked_secret_service_is_not_replaced_by_the_file() {
        let dir = TempDir::new("credential-locked");
        let secret = MemorySecret::default();
        secret.fail(locked());
        let store = store(secret, &dir);

        let read = store.read(&"studio".into()).unwrap_err();
        let write = store
            .write(&"studio".into(), &ObsPassword::from("studio-secret"))
            .unwrap_err();

        assert!(matches!(read, CredentialError::Locked(_)));
        assert!(matches!(write, CredentialError::Locked(_)));
        assert!(!dir.path().join("credentials.json").exists());
    }

    #[test]
    fn a_file_password_is_copied_into_the_secret_service_when_it_returns() {
        let dir = TempDir::new("credential-promote");
        let secret = MemorySecret::default();
        secret.fail(unavailable());
        let store = store(secret.clone(), &dir);
        store
            .write(&"studio".into(), &ObsPassword::from("studio-secret"))
            .unwrap();
        secret.available();

        let (password, home) = store.read_with_home(&"studio".into()).unwrap();

        assert_eq!(home, CredentialHome::SecretService);
        assert_eq!(password.unwrap().expose(), "studio-secret");
        assert_eq!(
            secret
                .passwords
                .lock()
                .unwrap()
                .get("studio")
                .map(String::as_str),
            Some("studio-secret")
        );
        assert!(!dir.path().join("credentials.json").exists());
    }

    #[test]
    fn a_delete_during_an_outage_stays_deleted_after_the_service_returns() {
        let dir = TempDir::new("credential-tombstone");
        let secret = MemorySecret::default();
        secret
            .passwords
            .lock()
            .unwrap()
            .insert("studio".into(), "old-secret".into());
        secret.fail(unavailable());
        let store = store(secret.clone(), &dir);
        store
            .write(&"studio".into(), &ObsPassword::from("file-secret"))
            .unwrap();

        let home = store.delete_with_home(&"studio".into()).unwrap();
        secret.available();
        let (password, later) = store.read_with_home(&"studio".into()).unwrap();

        assert_eq!(home, CredentialHome::LocalFile);
        assert!(password.is_none());
        assert_eq!(later, CredentialHome::SecretService);
        assert!(secret.passwords.lock().unwrap().get("studio").is_none());
    }

    #[test]
    fn a_locked_service_still_serves_a_password_already_kept_in_the_file() {
        let dir = TempDir::new("credential-locked-file");
        let secret = MemorySecret::default();
        secret.fail(unavailable());
        let store = store(secret.clone(), &dir);
        store
            .write(&"studio".into(), &ObsPassword::from("file-secret"))
            .unwrap();
        secret.fail(locked());

        let (password, home) = store.read_with_home(&"studio".into()).unwrap();
        let rejected = store
            .write(&"studio".into(), &ObsPassword::from("replacement"))
            .unwrap_err();
        let (kept, _) = store.read_with_home(&"studio".into()).unwrap();

        assert_eq!(home, CredentialHome::LocalFile);
        assert_eq!(password.unwrap().expose(), "file-secret");
        assert!(matches!(rejected, CredentialError::Locked(_)));
        assert_eq!(kept.unwrap().expose(), "file-secret");
    }

    #[test]
    fn a_secret_service_write_removes_the_local_copy() {
        let dir = TempDir::new("credential-clear-file");
        let secret = MemorySecret::default();
        secret.fail(unavailable());
        let store = store(secret.clone(), &dir);
        store
            .write(&"studio".into(), &ObsPassword::from("file-secret"))
            .unwrap();
        secret.available();

        let home = store
            .write_with_home(&"studio".into(), &ObsPassword::from("keyring-secret"))
            .unwrap();

        assert_eq!(home, CredentialHome::SecretService);
        assert!(!dir.path().join("credentials.json").exists());
        assert_eq!(
            secret
                .passwords
                .lock()
                .unwrap()
                .get("studio")
                .map(String::as_str),
            Some("keyring-secret")
        );
    }
}

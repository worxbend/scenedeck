//! Unencrypted password file for a machine with no Secret Service.
//!
//! GNOME Keyring and KWallet both speak `org.freedesktop.secrets` when they
//! are running. A custom session often has neither, and KWallet does not
//! advertise that name for D-Bus activation. This file is the fallback, not
//! a second keyring: mode `0600`, never `config.json`, and refused when the
//! path is a symlink.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::remove_file;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::secret_user;
use crate::domain::connection::credential::ObsPassword;
use crate::domain::connection::id::ConnectionId;
use crate::infra::error::CredentialError;
use crate::storage::lock::StoreLock;
use crate::storage::{atomic, lock, small_file};

const FILE_LIMIT: usize = 64 * 1024;
const SYMLINK: &str =
    "credentials.json is a symbolic link. SceneDeck does not follow symbolic links.";
const INVALID: &str =
    "credentials.json is not a valid password file. Remove it and save the password again.";

#[derive(Default, Serialize, Deserialize, PartialEq, Eq)]
struct Body {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    passwords: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    forgotten: BTreeSet<String>,
}

impl Body {
    fn is_empty(&self) -> bool {
        self.passwords.is_empty() && self.forgotten.is_empty()
    }
}

pub(in crate::storage::secret) struct LocalPasswordFile {
    path: PathBuf,
}

impl LocalPasswordFile {
    pub(in crate::storage::secret) fn at(path: PathBuf) -> Self {
        Self { path }
    }

    pub(in crate::storage::secret) fn in_config_dir() -> Self {
        Self::at(crate::storage::xdg::credentials_path())
    }

    pub(in crate::storage::secret) fn lock(&self) -> Result<LoadedPasswords, CredentialError> {
        let guard = lock::lock_store(&self.path).map_err(|error| io_error(&self.path, error))?;
        let body = load(&self.path)?;
        Ok(LoadedPasswords {
            path: self.path.clone(),
            _guard: guard,
            body,
        })
    }
}

pub(in crate::storage::secret) struct LoadedPasswords {
    path: PathBuf,
    _guard: StoreLock,
    body: Body,
}

impl LoadedPasswords {
    pub(in crate::storage::secret) fn password(
        &self,
        connection_id: &ConnectionId,
    ) -> Result<Option<ObsPassword>, CredentialError> {
        let key = secret_user(connection_id)?;
        Ok(self
            .body
            .passwords
            .get(&key)
            .cloned()
            .map(ObsPassword::from))
    }

    pub(in crate::storage::secret) fn is_forgotten(
        &self,
        connection_id: &ConnectionId,
    ) -> Result<bool, CredentialError> {
        let key = secret_user(connection_id)?;
        Ok(self.body.forgotten.contains(&key))
    }

    pub(in crate::storage::secret) fn remember(
        &mut self,
        connection_id: &ConnectionId,
        password: &ObsPassword,
    ) -> Result<(), CredentialError> {
        let key = secret_user(connection_id)?;
        self.body.forgotten.remove(&key);
        self.body
            .passwords
            .insert(key, password.expose().to_owned());
        self.persist()
    }

    pub(in crate::storage::secret) fn forget(
        &mut self,
        connection_id: &ConnectionId,
    ) -> Result<(), CredentialError> {
        let key = secret_user(connection_id)?;
        self.body.passwords.remove(&key);
        self.body.forgotten.insert(key);
        self.persist()
    }

    pub(in crate::storage::secret) fn clear(
        &mut self,
        connection_id: &ConnectionId,
    ) -> Result<(), CredentialError> {
        let key = secret_user(connection_id)?;
        let removed = self.body.passwords.remove(&key).is_some();
        let unmarked = self.body.forgotten.remove(&key);
        if removed || unmarked {
            self.persist()?;
        }
        Ok(())
    }

    fn persist(&self) -> Result<(), CredentialError> {
        if self.body.is_empty() {
            return remove_regular(&self.path);
        }
        let bytes = serde_json::to_vec_pretty(&self.body).map_err(|_| invalid_file())?;
        atomic::write(&self.path, &bytes).map_err(|error| io_error(&self.path, error))
    }
}

fn load(path: &Path) -> Result<Body, CredentialError> {
    refuse_symlink(path)?;
    match small_file::read_to_string(path, FILE_LIMIT) {
        Ok(raw) => serde_json::from_str(&raw).map_err(|_| invalid_file()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Body::default()),
        Err(error) => Err(io_error(path, error)),
    }
}

fn remove_regular(path: &Path) -> Result<(), CredentialError> {
    refuse_symlink(path)?;
    match remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(io_error(path, error)),
    }
}

fn refuse_symlink(path: &Path) -> Result<(), CredentialError> {
    if path
        .symlink_metadata()
        .is_ok_and(|metadata| metadata.file_type().is_symlink())
    {
        return Err(CredentialError::Backend(Arc::from(SYMLINK)));
    }
    Ok(())
}

fn invalid_file() -> CredentialError {
    CredentialError::Backend(Arc::from(INVALID))
}

fn io_error(path: &Path, error: io::Error) -> CredentialError {
    if small_file::is_symlink_refusal(path, &error) {
        return CredentialError::Backend(Arc::from(SYMLINK));
    }
    CredentialError::Backend(Arc::from(error.to_string()))
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;
    use crate::storage::test_support::TempDir;

    fn file(dir: &TempDir) -> LocalPasswordFile {
        LocalPasswordFile::at(dir.path().join("credentials.json"))
    }

    fn password(text: &str) -> ObsPassword {
        ObsPassword::from(text)
    }

    #[test]
    fn a_missing_file_stores_nothing() {
        let dir = TempDir::new("local-password-missing");
        let stored = file(&dir);

        let loaded = stored.lock().unwrap();

        assert!(loaded.password(&"studio".into()).unwrap().is_none());
        assert!(!loaded.is_forgotten(&"studio".into()).unwrap());
    }

    #[test]
    fn a_saved_password_is_private_and_round_trips() {
        let dir = TempDir::new("local-password-round-trip");
        let stored = file(&dir);
        let path = dir.path().join("credentials.json");
        let mut loaded = stored.lock().unwrap();
        loaded
            .remember(&"studio".into(), &password("studio-secret"))
            .unwrap();
        drop(loaded);

        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        let raw = std::fs::read_to_string(&path).unwrap();
        let again = stored.lock().unwrap();

        assert_eq!(mode & 0o077, 0, "mode {mode:o} is readable by someone else");
        assert!(raw.contains("studio-secret"));
        assert!(!raw.contains("config.json"));
        assert_eq!(
            again.password(&"studio".into()).unwrap().unwrap().expose(),
            "studio-secret"
        );
        assert!(again.password(&"event".into()).unwrap().is_none());
    }

    #[test]
    fn forgetting_hides_the_password_until_the_mark_is_cleared() {
        let dir = TempDir::new("local-password-forget");
        let stored = file(&dir);
        let mut loaded = stored.lock().unwrap();
        loaded
            .remember(&"studio".into(), &password("studio-secret"))
            .unwrap();

        loaded.forget(&"studio".into()).unwrap();

        assert!(loaded.password(&"studio".into()).unwrap().is_none());
        assert!(loaded.is_forgotten(&"studio".into()).unwrap());
        loaded.clear(&"studio".into()).unwrap();
        assert!(!loaded.is_forgotten(&"studio".into()).unwrap());
        assert!(!dir.path().join("credentials.json").exists());
    }

    #[test]
    fn a_symlink_is_refused_and_its_target_stays() {
        let dir = TempDir::new("local-password-symlink");
        let target = dir.path().join("elsewhere.json");
        std::fs::write(
            &target,
            b"{\"passwords\":{\"obs-websocket:studio\":\"kept\"}}",
        )
        .unwrap();
        let path = dir.path().join("credentials.json");
        std::os::unix::fs::symlink(&target, &path).unwrap();
        let stored = file(&dir);

        let error = stored.lock().map(|_| ()).unwrap_err();

        assert!(error.to_string().contains("symbolic link"), "{error}");
        assert_eq!(
            std::fs::read(&target).unwrap(),
            b"{\"passwords\":{\"obs-websocket:studio\":\"kept\"}}"
        );
    }

    #[test]
    fn an_unreadable_file_is_not_treated_as_an_empty_store() {
        let dir = TempDir::new("local-password-corrupt");
        let path = dir.path().join("credentials.json");
        std::fs::write(&path, b"not-json").unwrap();
        let stored = file(&dir);

        let error = stored.lock().map(|_| ()).unwrap_err();

        assert!(
            error.to_string().contains("not a valid password file"),
            "{error}"
        );
        assert!(!error.to_string().contains("not-json"));
    }

    #[test]
    fn an_empty_identity_names_no_entry() {
        let dir = TempDir::new("local-password-empty-id");
        let stored = file(&dir);
        let loaded = stored.lock().unwrap();

        let error = loaded.password(&"".into()).unwrap_err();

        assert!(matches!(error, CredentialError::InvalidIdentity));
    }
}

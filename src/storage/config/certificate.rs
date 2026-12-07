//! Read a saved connection's PKCS#12 when TLS asks for one.

use std::path::Path;

use crate::domain::connection::tls::{ConnectionSecurity, LoadedClientCertificate};
use crate::infra::error::AppError;

/// A client certificate is a small file. Larger than this is not one.
const CERTIFICATE_LIMIT: usize = 256 * 1024;

const CERTIFICATE_ERROR: &str = "could not read the client certificate";

/// The PKCS#12 for `security`, or `None` when TLS is off or no file is set.
///
/// The password comes from the named environment variable. An empty name
/// means the file has no password. A missing variable names itself and not
/// its value.
pub(crate) fn load_client_certificate(
    security: &ConnectionSecurity,
) -> Result<Option<LoadedClientCertificate>, AppError> {
    if !security.tls || security.client_certificate_file.is_empty() {
        return Ok(None);
    }
    let bytes = crate::storage::small_file::read(
        Path::new(&security.client_certificate_file),
        CERTIFICATE_LIMIT,
    )
    .map_err(|error| AppError::connection(format!("{CERTIFICATE_ERROR}: {error}")))?;
    Ok(Some(LoadedClientCertificate::new(
        bytes,
        pkcs12_password(&security.client_certificate_password_env)?,
    )))
}

fn pkcs12_password(name: &str) -> Result<String, AppError> {
    if name.is_empty() {
        return Ok(String::new());
    }
    match std::env::var(name) {
        Ok(value) => Ok(value),
        Err(std::env::VarError::NotPresent) => Err(AppError::connection(format!(
            "client certificate password environment variable {name} is not set"
        ))),
        Err(std::env::VarError::NotUnicode(_)) => Err(AppError::connection(format!(
            "client certificate password environment variable {name} is not Unicode"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::domain::connection::tls::ConnectionSecurity;

    #[test]
    fn tls_off_ignores_a_certificate_path() {
        let security = ConnectionSecurity {
            tls: false,
            client_certificate_file: "/tmp/unused.p12".into(),
            client_certificate_password_env: "SCENEDECK_P12_UNUSED".into(),
            relay_fingerprints: Vec::new(),
        };
        assert!(load_client_certificate(&security).unwrap().is_none());
    }

    #[test]
    fn the_pkcs12_password_comes_from_the_named_variable() {
        let isolated =
            crate::infra::isolated_test!().env("SCENEDECK_P12_FIXTURE", fixture_password());
        if !isolated.is_child() {
            isolated.run_child();
            return;
        }
        let dir = std::env::temp_dir().join(format!("scenedeck-p12-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("client.p12");
        std::fs::write(&path, b"fixture-bytes").unwrap();
        let loaded =
            load_client_certificate(&security(path.to_str().unwrap(), "SCENEDECK_P12_FIXTURE"))
                .unwrap()
                .unwrap();
        assert_eq!(loaded.pkcs12(), b"fixture-bytes");
        assert!(same_text(loaded.password(), fixture_password()));
        let missing =
            load_client_certificate(&security(path.to_str().unwrap(), "SCENEDECK_P12_ABSENT"));
        let message = missing.unwrap_err().to_string();
        assert!(message.contains("SCENEDECK_P12_ABSENT"));
        assert!(!message.contains(fixture_password()));
        let empty = load_client_certificate(&security(path.to_str().unwrap(), ""))
            .unwrap()
            .unwrap();
        assert!(empty.password().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    fn security(path: &str, env_name: &str) -> ConnectionSecurity {
        ConnectionSecurity {
            tls: true,
            client_certificate_file: path.into(),
            client_certificate_password_env: env_name.into(),
            relay_fingerprints: Vec::new(),
        }
    }

    fn fixture_password() -> &'static str {
        "p12-fixture"
    }

    fn same_text(left: &str, right: &str) -> bool {
        left == right
    }

    #[test]
    fn a_missing_certificate_keeps_the_io_error() {
        let path_text = format!(
            "/tmp/scenedeck-missing-cert-{}-absent.p12",
            std::process::id()
        );
        let missing = load_client_certificate(&security(&path_text, ""));
        let Err(error) = missing else {
            panic!("a missing certificate must fail");
        };
        let message = error.to_string();
        assert!(message.contains(CERTIFICATE_ERROR), "{message}");
        assert!(message.contains("os error"), "{message}");
        assert!(!message.contains("absent.p12"), "{message}");
    }
}

//! rustls client for a pinned relay leaf and an optional PKCS#12 identity.
//!
//! A non-empty pin list accepts the leaf when its SHA-256 is in the list.
//! It does not also require a public CA, so a self-signed relay certificate
//! works. An empty list keeps the Mozilla anchors the `obws` tls feature uses.

use std::sync::Arc;

use sha2::{Digest, Sha256};
use tokio_rustls::rustls::client::danger::{
    HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier,
};
use tokio_rustls::rustls::crypto::{verify_tls12_signature, verify_tls13_signature};
use tokio_rustls::rustls::pki_types::{
    CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, UnixTime,
};
use tokio_rustls::rustls::{
    ClientConfig, DigitallySignedStruct, Error, RootCertStore, SignatureScheme,
};

use crate::domain::connection::tls::{
    ConnectionSecurity, LoadedClientCertificate, RelayFingerprint,
};
use crate::infra::error::AppError;

const CERTIFICATE_ERROR: &str = "could not read the client certificate";

/// PKCS#12 SHA-1 KDF iterations this process will run. Legitimate files sit
/// far below it; a count near `u32::MAX` would stall the connect task.
const PKCS12_KDF_ITERATION_CEILING: u64 = 1_000_000;

pub(super) fn client_config(
    security: &ConnectionSecurity,
    client_certificate: Option<&LoadedClientCertificate>,
) -> Result<Arc<ClientConfig>, AppError> {
    let _ = ring_provider().install_default();
    let with_verifier = verifier(security)?;
    let config = match client_identity(security, client_certificate)? {
        Some((certs, key)) => with_verifier
            .with_client_auth_cert(certs, key)
            .map_err(|_| AppError::connection(CERTIFICATE_ERROR))?,
        None => with_verifier.with_no_client_auth(),
    };
    Ok(Arc::new(config))
}

fn verifier(
    security: &ConnectionSecurity,
) -> Result<
    tokio_rustls::rustls::ConfigBuilder<
        ClientConfig,
        tokio_rustls::rustls::client::WantsClientCert,
    >,
    AppError,
> {
    if security.relay_fingerprints.is_empty() {
        let roots = RootCertStore {
            roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
        };
        return Ok(ClientConfig::builder().with_root_certificates(roots));
    }
    Ok(ClientConfig::builder()
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(PinnedLeaf {
            fingerprints: security.relay_fingerprints.clone(),
        })))
}

fn client_identity(
    security: &ConnectionSecurity,
    client_certificate: Option<&LoadedClientCertificate>,
) -> Result<Option<(Vec<CertificateDer<'static>>, PrivateKeyDer<'static>)>, AppError> {
    if security.client_certificate_file.is_empty() {
        return Ok(None);
    }
    let loaded = client_certificate.ok_or_else(certificate_error)?;
    let parsed = p12::PFX::parse(loaded.pkcs12()).map_err(|_| certificate_error())?;
    if !pkcs12_mac_ok(&parsed, loaded.password()) {
        return Err(certificate_error());
    }
    let bags = parsed
        .bags(loaded.password())
        .map_err(|_| certificate_error())?;
    if !shrouded_keys_within_ceiling(&bags) {
        return Err(certificate_error());
    }
    let certs = parsed
        .cert_x509_bags(loaded.password())
        .map_err(|_| certificate_error())?;
    let mut keys = parsed
        .key_bags(loaded.password())
        .map_err(|_| certificate_error())?;
    let key = keys.pop().ok_or_else(certificate_error)?;
    if certs.is_empty() {
        return Err(certificate_error());
    }
    Ok(Some((
        certs.into_iter().map(CertificateDer::from).collect(),
        PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key)),
    )))
}

fn certificate_error() -> AppError {
    AppError::connection(CERTIFICATE_ERROR)
}

/// A missing MAC is not a password match. `verify_mac` is true in that case,
/// and it runs the file's iteration count, so both checks come first.
fn pkcs12_mac_ok(parsed: &p12::PFX, password: &str) -> bool {
    let Some(mac) = &parsed.mac_data else {
        return false;
    };
    if u64::from(mac.iterations) > PKCS12_KDF_ITERATION_CEILING {
        return false;
    }
    if !content_pbe_within_ceiling(&parsed.auth_safe) {
        return false;
    }
    parsed.verify_mac(password)
}

fn content_pbe_within_ceiling(content: &p12::ContentInfo) -> bool {
    match content {
        p12::ContentInfo::EncryptedData(encrypted) => pbe_within_ceiling(
            &encrypted
                .encrypted_content_info
                .content_encryption_algorithm,
        ),
        p12::ContentInfo::Data(_) | p12::ContentInfo::OtherContext(_) => true,
    }
}

fn shrouded_keys_within_ceiling(bags: &[p12::SafeBag]) -> bool {
    bags.iter().all(|bag| match &bag.bag {
        p12::SafeBagKind::Pkcs8ShroudedKeyBag(info) => {
            pbe_within_ceiling(&info.encryption_algorithm)
        }
        _ => true,
    })
}

fn pbe_within_ceiling(algorithm: &p12::AlgorithmIdentifier) -> bool {
    match algorithm {
        p12::AlgorithmIdentifier::PbewithSHAAnd40BitRC2CBC(params)
        | p12::AlgorithmIdentifier::PbeWithSHAAnd3KeyTripleDESCBC(params) => {
            params.iterations <= PKCS12_KDF_ITERATION_CEILING
        }
        p12::AlgorithmIdentifier::Sha1 | p12::AlgorithmIdentifier::OtherAlg(_) => true,
    }
}

#[derive(Debug)]
struct PinnedLeaf {
    fingerprints: Vec<RelayFingerprint>,
}

impl ServerCertVerifier for PinnedLeaf {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &tokio_rustls::rustls::pki_types::ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        let digest = Sha256::digest(end_entity.as_ref());
        if self
            .fingerprints
            .iter()
            .any(|pin| pin.as_bytes().as_slice() == digest.as_slice())
        {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(Error::InvalidCertificate(
                tokio_rustls::rustls::CertificateError::ApplicationVerificationFailure,
            ))
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        verify_tls12_signature(message, cert, dss, &schemes())
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        verify_tls13_signature(message, cert, dss, &schemes())
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        schemes().supported_schemes()
    }
}

/// `ring` is the provider the `obws` tls feature installs. rustls 0.23.48 marks
/// it deprecated because it has no post-quantum suite; aws-lc is a different
/// provider and stays out of this graph.
#[expect(deprecated)]
pub(super) fn ring_provider() -> tokio_rustls::rustls::crypto::CryptoProvider {
    tokio_rustls::rustls::crypto::ring::default_provider()
}

fn schemes() -> tokio_rustls::rustls::crypto::WebPkiSupportedAlgorithms {
    ring_provider().signature_verification_algorithms
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::connection::tls::{ConnectionSecurity, LoadedClientCertificate};

    fn open_identity(bytes: Vec<u8>, password: &str) -> Result<(), AppError> {
        let security = ConnectionSecurity {
            client_certificate_file: "client.p12".into(),
            ..ConnectionSecurity::default()
        };
        let loaded = LoadedClientCertificate::new(bytes, password.to_owned());
        client_identity(&security, Some(&loaded)).map(|_| ())
    }

    #[test]
    fn a_present_mac_within_the_ceiling_opens_and_a_missing_or_huge_mac_does_not() {
        let password = "secret";
        let pfx = p12::PFX::new(b"cert", b"key", None, password, "client").unwrap();
        let bytes = pfx.to_der();
        assert!(open_identity(bytes.clone(), password).is_ok());
        assert!(open_identity(bytes, "other").is_err());

        let mut macless = p12::PFX::parse(&pfx.to_der()).unwrap();
        macless.mac_data = None;
        let error = open_identity(macless.to_der(), password).unwrap_err();
        assert_eq!(
            error.to_string(),
            "OBS connection failed: could not read the client certificate"
        );

        let mut expensive = p12::PFX::parse(&pfx.to_der()).unwrap();
        let iterations = u32::try_from(PKCS12_KDF_ITERATION_CEILING).unwrap() + 1;
        expensive.mac_data.as_mut().unwrap().iterations = iterations;
        assert!(open_identity(expensive.to_der(), password).is_err());
    }

    #[test]
    fn a_shrouded_key_above_the_ceiling_is_not_presented() {
        let over = shrouded_bag(PKCS12_KDF_ITERATION_CEILING + 1);
        let under = shrouded_bag(2048);
        assert!(!shrouded_keys_within_ceiling(&[over]));
        assert!(shrouded_keys_within_ceiling(&[under]));
    }

    fn shrouded_bag(iterations: u64) -> p12::SafeBag {
        p12::SafeBag {
            bag: p12::SafeBagKind::Pkcs8ShroudedKeyBag(p12::EncryptedPrivateKeyInfo {
                encryption_algorithm: p12::AlgorithmIdentifier::PbeWithSHAAnd3KeyTripleDESCBC(
                    p12::Pkcs12PbeParams {
                        salt: vec![1, 2, 3, 4],
                        iterations,
                    },
                ),
                encrypted_data: vec![0],
            }),
            attributes: Vec::new(),
        }
    }
}

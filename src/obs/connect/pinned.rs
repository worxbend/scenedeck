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
    let loaded = client_certificate.ok_or_else(|| AppError::connection(CERTIFICATE_ERROR))?;
    let parsed =
        p12::PFX::parse(loaded.pkcs12()).map_err(|_| AppError::connection(CERTIFICATE_ERROR))?;
    if !parsed.verify_mac(loaded.password()) {
        return Err(AppError::connection(CERTIFICATE_ERROR));
    }
    let certs = parsed
        .cert_x509_bags(loaded.password())
        .map_err(|_| AppError::connection(CERTIFICATE_ERROR))?;
    let mut keys = parsed
        .key_bags(loaded.password())
        .map_err(|_| AppError::connection(CERTIFICATE_ERROR))?;
    let key = keys
        .pop()
        .ok_or_else(|| AppError::connection(CERTIFICATE_ERROR))?;
    if certs.is_empty() {
        return Err(AppError::connection(CERTIFICATE_ERROR));
    }
    Ok(Some((
        certs.into_iter().map(CertificateDer::from).collect(),
        PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key)),
    )))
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

//! Loopback `wss://` and `ws://` dials. Certificates are generated here and
//! removed with the fixture directory. Nothing in this file prints a key, a
//! PKCS#12 password, a PEM block, or the OBS password.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use base64::Engine;
use futures_util::{SinkExt, StreamExt};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpListener;
use tokio_rustls::rustls::client::danger::HandshakeSignatureValid;
use tokio_rustls::rustls::crypto::{verify_tls12_signature, verify_tls13_signature};
use tokio_rustls::rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use tokio_rustls::rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use tokio_rustls::rustls::{
    DigitallySignedStruct, DistinguishedName, Error, ServerConfig, SignatureScheme,
};
use tokio_websockets::{Message, ServerBuilder, WebSocketStream};

use crate::domain::connection::credential::ObsPassword;
use crate::domain::connection::tls::{
    ConnectionSecurity, LoadedClientCertificate, RelayFingerprint,
};
use crate::domain::test_support::endpoint;
use crate::infra::error::AppError;
use crate::obs::client::ObsClient;
use crate::obs::testing::loopback_connection;
use crate::obs::testing::wire::{self, Reply};

const HELLO_WITH_CHALLENGE: &str = concat!(
    r#"{"op":0,"d":{"obsWebSocketVersion":"5.5.0","rpcVersion":1,"authentication":{"#,
    r#""challenge":"fixture-challenge","salt":"fixture-salt"}}}"#,
);
const IDENTIFIED: &str = r#"{"op":2,"d":{"negotiatedRpcVersion":1}}"#;
const DIAL_LIMIT: Duration = Duration::from_secs(8);

#[tokio::test]
async fn pinned_client_certificate_opens_the_websocket_and_sends_the_password() {
    let materials = Materials::generate();
    let saw_password = Arc::new(AtomicBool::new(false));
    let (listener, port) = bind().await;
    let server = tokio::spawn(accept_tls(
        listener,
        server_config(
            &materials.server_cert,
            &materials.server_key,
            &materials.client_der,
        ),
        Arc::clone(&saw_password),
        true,
    ));

    let connected = dial(
        port,
        &materials.security(true, vec![fingerprint(&materials.server_cert)]),
        Some(materials.loaded()),
        Some(ObsPassword::from(fixture_password())),
    )
    .await;

    server.abort();
    assert_dial_ok(connected);
    assert!(
        saw_password.load(Ordering::SeqCst),
        "the OBS password handshake was not sent"
    );
}

#[tokio::test]
async fn a_different_server_leaf_is_refused_before_the_password() {
    let materials = Materials::generate();
    let saw_frame = Arc::new(AtomicBool::new(false));
    let (listener, port) = bind().await;
    let server = tokio::spawn(accept_tls(
        listener,
        server_config(
            &materials.other_cert,
            &materials.other_key,
            &materials.client_der,
        ),
        Arc::clone(&saw_frame),
        false,
    ));

    let connected = dial(
        port,
        &materials.security(true, vec![fingerprint(&materials.server_cert)]),
        Some(materials.loaded()),
        Some(ObsPassword::from(fixture_password())),
    )
    .await;

    match tokio::time::timeout(Duration::from_secs(2), server).await {
        Ok(Ok(())) => {}
        Ok(Err(_)) => panic!("the test server panicked"),
        Err(_) => panic!("the test server did not finish"),
    }
    assert!(connected.is_err(), "a different leaf was accepted");
    assert!(
        !saw_frame.load(Ordering::SeqCst),
        "the OBS password was sent"
    );
}

#[tokio::test]
async fn tls_false_opens_a_plain_websocket_and_ignores_the_certificate_fields() {
    let materials = Materials::generate();
    let (listener, port) = wire::listen().await;
    let server = tokio::spawn(plain_obs(listener));
    let security = materials.security(false, vec![fingerprint(&materials.server_cert)]);

    let connected = dial(
        port,
        &security,
        Some(materials.loaded()),
        Some(ObsPassword::from(fixture_password())),
    )
    .await;

    server.abort();
    assert_dial_ok(connected);
}

#[tokio::test]
async fn omitted_tls_fields_keep_the_plain_websocket() {
    let (listener, port) = wire::listen().await;
    let server = tokio::spawn(plain_obs(listener));

    let connected = dial(port, &ConnectionSecurity::default(), None, None).await;

    server.abort();
    assert_dial_ok(connected);
    assert!(!ConnectionSecurity::default().tls);
}

fn assert_dial_ok(result: Result<(ObsClient, crate::obs::event::ObsEventStream), AppError>) {
    if let Err(error) = result {
        panic!("dial failed: {}", safe_error(&error));
    }
}

fn safe_error(error: &AppError) -> String {
    let message = error.to_string();
    if message.contains("BEGIN") || message.contains(fixture_password()) {
        return "redacted failure".to_owned();
    }
    message
}

async fn dial(
    port: u16,
    security: &ConnectionSecurity,
    certificate: Option<LoadedClientCertificate>,
    password: Option<ObsPassword>,
) -> Result<(ObsClient, crate::obs::event::ObsEventStream), AppError> {
    let result = tokio::time::timeout(
        DIAL_LIMIT,
        ObsClient::connect(
            &endpoint::loopback(port),
            loopback_connection(),
            password.as_ref(),
            security,
            certificate.as_ref(),
        ),
    )
    .await;
    result.unwrap_or_else(|_| panic!("dial timed out"))
}

async fn bind() -> (TcpListener, u16) {
    let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))
        .await
        .unwrap_or_else(|_| panic!("could not bind the test listener"));
    let port = listener
        .local_addr()
        .unwrap_or_else(|_| panic!("the test listener has no port"))
        .port();
    (listener, port)
}

async fn accept_tls(
    listener: TcpListener,
    config: Arc<ServerConfig>,
    saw: Arc<AtomicBool>,
    expect_open: bool,
) {
    let Ok((tcp, _)) = listener.accept().await else {
        return;
    };
    let connector = tokio_rustls::TlsAcceptor::from(config);
    let Ok(tls) = connector.accept(tcp).await else {
        return;
    };
    if expect_open {
        speak_obs(tls, &saw).await;
    } else if let Ok((_, mut socket)) = ServerBuilder::new().accept(tls).await {
        if next_text(&mut socket).await.is_some() {
            saw.store(true, Ordering::SeqCst);
        }
    }
}

async fn speak_obs<S>(stream: S, saw_password: &AtomicBool)
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let (_, mut socket) = ServerBuilder::new()
        .accept(stream)
        .await
        .unwrap_or_else(|_| panic!("websocket accept failed"));
    send_text(&mut socket, HELLO_WITH_CHALLENGE).await;
    let identify = next_text(&mut socket)
        .await
        .unwrap_or_else(|| panic!("identify frame missing"));
    let sent = authentication_field(&identify)
        .is_some_and(|got| same_text(&got, &expected_authentication()));
    drop(identify);
    saw_password.store(sent, Ordering::SeqCst);
    send_text(&mut socket, IDENTIFIED).await;
    let request = next_text(&mut socket)
        .await
        .unwrap_or_else(|| panic!("version request missing"));
    send_text(&mut socket, &version_reply(&request)).await;
    std::future::pending::<()>().await;
}

async fn plain_obs(listener: TcpListener) {
    let (mut socket, _) = wire::accept_with_identify(listener).await;
    let request = wire::read_json(&mut socket).await;
    let reply = Reply::Ok(wire::version(&[]));
    wire::send_json(&mut socket, &wire::response(&request, &reply)).await;
    std::future::pending::<()>().await;
}

async fn send_text<S>(socket: &mut WebSocketStream<S>, frame: &str)
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    socket
        .send(Message::text(frame.to_owned()))
        .await
        .unwrap_or_else(|_| panic!("websocket send failed"));
}

async fn next_text<S>(socket: &mut WebSocketStream<S>) -> Option<String>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let message = match socket.next().await {
        Some(Ok(message)) => message,
        _ => return None,
    };
    message.as_text().map(ToOwned::to_owned)
}

fn version_reply(request: &str) -> String {
    let value =
        serde_json::from_str(request).unwrap_or_else(|_| panic!("version request was not json"));
    wire::response(&value, &Reply::Ok(wire::version(&[]))).to_string()
}

fn authentication_field(frame: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(frame).ok()?;
    value
        .pointer("/d/authentication")
        .and_then(|item| item.as_str())
        .map(str::to_owned)
}

fn expected_authentication() -> String {
    obs_authentication(fixture_password(), "fixture-salt", "fixture-challenge")
}

fn obs_authentication(password: &str, salt: &str, challenge: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(password.as_bytes());
    hasher.update(salt.as_bytes());
    let secret = base64::engine::general_purpose::STANDARD.encode(hasher.finalize());
    let mut hasher = Sha256::new();
    hasher.update(secret.as_bytes());
    hasher.update(challenge.as_bytes());
    base64::engine::general_purpose::STANDARD.encode(hasher.finalize())
}

fn same_text(left: &str, right: &str) -> bool {
    left == right
}

fn fixture_password() -> &'static str {
    "p12-fixture"
}

fn fingerprint(der: &[u8]) -> RelayFingerprint {
    let digest = Sha256::digest(der);
    let mut hex = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(hex, "{byte:02x}");
    }
    RelayFingerprint::parse(&format!("sha256:{hex}"))
        .unwrap_or_else(|_| panic!("fingerprint was not 64 hex digits"))
}

fn install_ring() {
    let _ = super::pinned::ring_provider().install_default();
}

fn server_config(cert: &[u8], key: &[u8], client_der: &[u8]) -> Arc<ServerConfig> {
    install_ring();
    let config = ServerConfig::builder()
        .with_client_cert_verifier(Arc::new(ExactClient {
            der: client_der.to_vec(),
        }))
        .with_single_cert(
            vec![CertificateDer::from(cert.to_vec())],
            PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.to_vec())),
        )
        .unwrap_or_else(|_| panic!("the test certificate did not load"));
    Arc::new(config)
}

#[derive(Debug)]
struct ExactClient {
    der: Vec<u8>,
}

impl ClientCertVerifier for ExactClient {
    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &[]
    }

    fn verify_client_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _now: tokio_rustls::rustls::pki_types::UnixTime,
    ) -> Result<ClientCertVerified, Error> {
        if end_entity.as_ref() == self.der.as_slice() {
            Ok(ClientCertVerified::assertion())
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
        verify_tls12_signature(message, cert, dss, &verification_schemes())
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        verify_tls13_signature(message, cert, dss, &verification_schemes())
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        verification_schemes().supported_schemes()
    }
}

fn verification_schemes() -> tokio_rustls::rustls::crypto::WebPkiSupportedAlgorithms {
    super::pinned::ring_provider().signature_verification_algorithms
}

struct Materials {
    dir: FixtureDir,
    server_cert: Vec<u8>,
    server_key: Vec<u8>,
    other_cert: Vec<u8>,
    other_key: Vec<u8>,
    client_der: Vec<u8>,
    client_p12: Vec<u8>,
}

impl Materials {
    fn generate() -> Self {
        let dir = FixtureDir::new();
        let (server_cert, server_key) = identity(dir.path(), "server");
        let (other_cert, other_key) = identity(dir.path(), "other");
        let (client_der, client_key) = identity(dir.path(), "client");
        let p12 = p12::PFX::new(&client_der, &client_key, None, fixture_password(), "client")
            .unwrap_or_else(|| panic!("could not build the test certificate"));
        let client_p12 = p12.to_der();
        std::fs::write(dir.path().join("client.p12"), &client_p12)
            .unwrap_or_else(|_| panic!("could not store the test certificate"));
        Self {
            dir,
            server_cert,
            server_key,
            other_cert,
            other_key,
            client_der,
            client_p12,
        }
    }

    fn loaded(&self) -> LoadedClientCertificate {
        LoadedClientCertificate::new(self.client_p12.clone(), fixture_password().to_owned())
    }

    fn security(&self, tls: bool, pins: Vec<RelayFingerprint>) -> ConnectionSecurity {
        ConnectionSecurity {
            tls,
            client_certificate_file: self.dir.path().join("client.p12").display().to_string(),
            client_certificate_password_env: "SCENEDECK_TEST_P12".into(),
            relay_fingerprints: pins,
        }
    }
}

fn identity(dir: &Path, name: &str) -> (Vec<u8>, Vec<u8>) {
    let key_pem = format!("{name}.key");
    let cert_pem = format!("{name}.crt");
    let key_der = format!("{name}.pk8");
    let cert_der = format!("{name}.der");
    openssl(
        dir,
        &[
            "req",
            "-x509",
            "-newkey",
            "ec",
            "-pkeyopt",
            "ec_paramgen_curve:prime256v1",
            "-noenc",
            "-keyout",
            &key_pem,
            "-out",
            &cert_pem,
            "-days",
            "1",
            "-subj",
            "/CN=127.0.0.1",
            "-addext",
            "subjectAltName=IP:127.0.0.1",
        ],
    );
    openssl(
        dir,
        &[
            "pkcs8", "-topk8", "-nocrypt", "-in", &key_pem, "-outform", "DER", "-out", &key_der,
        ],
    );
    openssl(
        dir,
        &[
            "x509", "-in", &cert_pem, "-outform", "DER", "-out", &cert_der,
        ],
    );
    let cert = std::fs::read(dir.join(&cert_der))
        .unwrap_or_else(|_| panic!("could not read the test certificate"));
    let key =
        std::fs::read(dir.join(&key_der)).unwrap_or_else(|_| panic!("could not read the test key"));
    let _ = std::fs::remove_file(dir.join(key_pem));
    let _ = std::fs::remove_file(dir.join(cert_pem));
    (cert, key)
}

fn openssl(dir: &Path, args: &[&str]) {
    let status = Command::new("openssl")
        .args(args)
        .current_dir(dir)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap_or_else(|_| panic!("openssl did not start"));
    assert!(status.success(), "openssl exited {status}");
}

struct FixtureDir(PathBuf);

impl FixtureDir {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "scenedeck-wss-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|elapsed| elapsed.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir(&dir)
            .unwrap_or_else(|_| panic!("could not create the test fixture directory"));
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for FixtureDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

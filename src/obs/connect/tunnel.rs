//! Carry a finished TLS stream into `obws`.
//!
//! `obws` opens its own socket. The handshake, including the OBS password,
//! runs on this loopback `ws://` only after the relay leaf has been accepted.

use std::net::{IpAddr, Ipv4Addr};
use std::num::NonZeroU16;
use std::sync::Arc;

use obws::Client;
use tokio::io::AsyncWriteExt;
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::rustls::pki_types::ServerName;
use tokio_rustls::rustls::ClientConfig;

use crate::domain::connection::credential::ObsPassword;
use crate::domain::connection::endpoint::{ObsEndpoint, ObsHost};
use crate::infra::error::AppError;

use super::handshake;

pub(super) async fn open(
    endpoint: &ObsEndpoint,
    password: Option<&ObsPassword>,
    config: Arc<ClientConfig>,
) -> Result<Client, AppError> {
    let remote = connect_tls(endpoint, config).await?;
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .await
        .map_err(AppError::connection)?;
    let port = listener.local_addr().map_err(AppError::connection)?.port();
    // The copy has to run beside `obws`, which opens its own socket. A Tokio
    // task is reserved for the controller, so the blocking pool drives it.
    let runtime = tokio::runtime::Handle::current();
    let tunnel = tokio::task::spawn_blocking(move || runtime.block_on(splice(listener, remote)));
    let local = ObsEndpoint::new(
        ObsHost::Ip(IpAddr::V4(Ipv4Addr::LOCALHOST)),
        NonZeroU16::new(port)
            .ok_or_else(|| AppError::connection("the local tunnel has no port"))?,
    );
    match handshake(&local, password, false).await {
        Ok(client) => Ok(client),
        Err(error) => {
            let _ = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await;
            let _ = tunnel.await;
            Err(error)
        }
    }
}

async fn connect_tls(
    endpoint: &ObsEndpoint,
    config: Arc<ClientConfig>,
) -> Result<tokio_rustls::client::TlsStream<TcpStream>, AppError> {
    let tcp = match endpoint.host() {
        ObsHost::Ip(address) => TcpStream::connect((*address, endpoint.port().get())).await,
        ObsHost::Dns(name) => {
            TcpStream::connect((name.trim_end_matches('.'), endpoint.port().get())).await
        }
    }
    .map_err(|_| AppError::connection("could not reach OBS"))?;
    tcp.set_nodelay(true).map_err(AppError::connection)?;
    let name = server_name(endpoint.host())?;
    tokio_rustls::TlsConnector::from(config)
        .connect(name, tcp)
        .await
        .map_err(|error| AppError::connection(format!("TLS handshake failed: {error}")))
}

fn server_name(host: &ObsHost) -> Result<ServerName<'static>, AppError> {
    let name = match host {
        ObsHost::Ip(address) => address.to_string(),
        ObsHost::Dns(name) => name.trim_end_matches('.').to_owned(),
    };
    ServerName::try_from(name)
        .map_err(|_| AppError::connection("the OBS host is not a TLS server name"))
}

async fn splice(listener: TcpListener, mut remote: tokio_rustls::client::TlsStream<TcpStream>) {
    let Ok((mut local, _)) = listener.accept().await else {
        return;
    };
    let _ = local.set_nodelay(true);
    let _ = tokio::io::copy_bidirectional(&mut local, &mut remote).await;
    let _ = local.shutdown().await;
    let _ = remote.shutdown().await;
}

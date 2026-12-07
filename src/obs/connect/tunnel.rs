//! Carry a finished TLS stream into `obws`.
//!
//! `obws` opens its own socket. The handshake, including the OBS password,
//! runs on this loopback `ws://` only after the relay leaf has been accepted.

use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4};
use std::num::NonZeroU16;
use std::path::Path;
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
    loop {
        let Ok((mut local, _)) = listener.accept().await else {
            return;
        };
        // The listen port is visible from bind until accept. Copy bytes only
        // for the socket this process opened; close every other peer first.
        if !connecting_socket_is_ours(&local) {
            drop(local);
            continue;
        }
        let _ = local.set_nodelay(true);
        let _ = tokio::io::copy_bidirectional(&mut local, &mut remote).await;
        let _ = local.shutdown().await;
        let _ = remote.shutdown().await;
        return;
    }
}

/// `/proc` reports these files as empty, then returns the bytes. Past this
/// the owner check fails closed instead of reading an unbounded table.
const PROC_READ_LIMIT: usize = 1024 * 1024;

/// True when `/proc/net/tcp` records this process as the owner of the socket
/// that connected to `stream`. Unreadable proc data is not a match.
fn connecting_socket_is_ours(stream: &TcpStream) -> bool {
    let (Ok(SocketAddr::V4(connector)), Ok(SocketAddr::V4(listener))) =
        (stream.peer_addr(), stream.local_addr())
    else {
        return false;
    };
    let (Ok(table), Ok(status)) = (
        crate::storage::small_file::read_to_string(Path::new("/proc/net/tcp"), PROC_READ_LIMIT),
        crate::storage::small_file::read_to_string(Path::new("/proc/self/status"), PROC_READ_LIMIT),
    ) else {
        return false;
    };
    let Some(uid) = proc_status_fsuid(&status) else {
        return false;
    };
    proc_tcp_connector_uid(&table, connector, listener) == Some(uid)
}

/// Filesystem uid, the owner `/proc/net/tcp` stores for a socket.
fn proc_status_fsuid(status: &str) -> Option<u32> {
    let line = status.lines().find(|line| line.starts_with("Uid:"))?;
    line.split_whitespace().nth(4)?.parse().ok()
}

/// Uid of the TCP row whose local address is `connector` and whose remote
/// address is `listener`. That row is the connecting socket, not the accepted one.
fn proc_tcp_connector_uid(
    table: &str,
    connector: SocketAddrV4,
    listener: SocketAddrV4,
) -> Option<u32> {
    let want_local = proc_tcp_address(connector);
    let want_remote = proc_tcp_address(listener);
    let mut found = None;
    for line in table.lines().skip(1) {
        let mut fields = line.split_whitespace();
        let (Some(_index), Some(local), Some(remote)) =
            (fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        if !local.eq_ignore_ascii_case(&want_local) || !remote.eq_ignore_ascii_case(&want_remote) {
            continue;
        }
        let uid = fields.nth(4)?.parse().ok()?;
        if found.is_some_and(|seen: u32| seen != uid) {
            return None;
        }
        found = Some(uid);
    }
    found
}

/// `/proc/net/tcp` prints an IPv4 address little-endian.
fn proc_tcp_address(addr: SocketAddrV4) -> String {
    let ip = u32::from(*addr.ip()).swap_bytes();
    format!("{ip:08X}:{:04X}", addr.port())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proc_tcp_uid_is_the_connecting_socket_and_fsuid_is_the_fourth_field() {
        let connector: SocketAddrV4 = "127.0.0.1:40000".parse().unwrap();
        let listener: SocketAddrV4 = "127.0.0.1:4455".parse().unwrap();
        let local = proc_tcp_address(connector);
        let remote = proc_tcp_address(listener);
        let table = format!(
            "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n   \
             0: {local} {remote} 01 00000000:00000000 00:00000000 00000000  1000        0 1 1 0 100 0 0 10 0\n   \
             1: {remote} {local} 01 00000000:00000000 00:00000000 00000000  2000        0 2 1 0 100 0 0 10 0\n"
        );
        assert_eq!(
            proc_tcp_connector_uid(&table, connector, listener),
            Some(1000)
        );
        assert_eq!(
            proc_status_fsuid("Uid:\t1000\t1000\t1000\t1000\n"),
            Some(1000)
        );
        assert_eq!(
            proc_status_fsuid("Uid:\t1\t2\t3\t4\n"),
            Some(4),
            "the kernel stores fsuid"
        );
        let swapped = format!(
            "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n   \
             0: {remote} {local} 01 00000000:00000000 00:00000000 00000000  2000        0 2\n"
        );
        assert_eq!(proc_tcp_connector_uid(&swapped, connector, listener), None);
    }

    #[test]
    fn proc_owner_tables_fit_the_bounded_read() {
        let status = crate::storage::small_file::read_to_string(
            Path::new("/proc/self/status"),
            PROC_READ_LIMIT,
        )
        .unwrap();
        let table =
            crate::storage::small_file::read_to_string(Path::new("/proc/net/tcp"), PROC_READ_LIMIT)
                .unwrap();
        assert!(status.lines().any(|line| line.starts_with("Uid:")));
        assert!(table
            .lines()
            .next()
            .is_some_and(|line| line.contains("local_address")));
    }
}

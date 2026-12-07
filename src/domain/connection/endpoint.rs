//! The OBS WebSocket endpoint as a value, and facts about it that need no
//! network access.

use std::fmt;
use std::net::{IpAddr, Ipv6Addr};
use std::num::NonZeroU16;
use std::str::FromStr;

/// Why typed or stored host and port text is not an endpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EndpointError {
    EmptyHost,
    /// The host is neither an IP address nor a DNS name made of ASCII
    /// letters, digits, `-`, `_` and `.`.
    InvalidHost,
    /// The port is not a number from 1 to 65535.
    InvalidPort,
}

/// An OBS host: an IP address, or a DNS name exactly as it was written.
///
/// A DNS name keeps its case and any trailing dot, because its spelling is
/// part of the endpoint key that existing show workspaces, preflight plans
/// and the legacy registry owner were filed under. Folding spellings of one
/// host together needs a migration of those stored keys first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ObsHost {
    Ip(IpAddr),
    Dns(String),
}

impl FromStr for ObsHost {
    type Err = EndpointError;

    /// Accepts the host exactly as given: callers trim typed text first.
    /// IPv6 is accepted with or without brackets.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        if text.is_empty() {
            return Err(EndpointError::EmptyHost);
        }
        if let Ok(address) = text.parse::<IpAddr>() {
            return Ok(Self::Ip(address));
        }
        if let Some(address) = text
            .strip_prefix('[')
            .and_then(|inner| inner.strip_suffix(']'))
            .and_then(|inner| inner.parse::<Ipv6Addr>().ok())
        {
            return Ok(Self::Ip(IpAddr::V6(address)));
        }
        // A lone dot is the DNS root, which no OBS listens on.
        if text == "." || !text.chars().all(is_dns_host_char) {
            return Err(EndpointError::InvalidHost);
        }
        Ok(Self::Dns(text.to_owned()))
    }
}

/// Whether `c` may appear in a DNS host.
///
/// An allow-list, so no control, percent, backslash or URI delimiter
/// character can reach the `ws://host:port` URI. ASCII only: the WebSocket
/// client refuses any other byte in a URI, so an internationalised name
/// connects only in its `xn--` form. `_` stays allowed for container and
/// NetBIOS-style names.
fn is_dns_host_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')
}

impl ObsHost {
    /// Whether this host names this machine, so OBS traffic to it never
    /// leaves the loopback interface.
    ///
    /// obs-websocket serves plain `ws://`: the authentication exchange and
    /// every command travel unencrypted. Only a loopback host keeps them off
    /// the network, so any host this cannot prove local is treated as
    /// remote. That includes names such as `obs.local` or `*.localhost`
    /// whose resolution depends on the system resolver.
    ///
    /// Local: `localhost` in any case with an optional trailing dot, any
    /// IPv4 address in `127.0.0.0/8`, `::1`, and IPv4-mapped loopback such
    /// as `::ffff:127.0.0.1`.
    pub(crate) fn is_loopback(&self) -> bool {
        match self {
            Self::Ip(address) => address.to_canonical().is_loopback(),
            Self::Dns(name) => name
                .strip_suffix('.')
                .unwrap_or(name)
                .eq_ignore_ascii_case("localhost"),
        }
    }
}

/// The host as it appears in a URI: IPv6 in brackets, so the port that
/// follows it cannot be read as one more address group.
impl fmt::Display for ObsHost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ip(IpAddr::V6(address)) => write!(f, "[{address}]"),
            Self::Ip(IpAddr::V4(address)) => write!(f, "{address}"),
            Self::Dns(name) => f.write_str(name),
        }
    }
}

/// Where an OBS WebSocket server listens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ObsEndpoint {
    host: ObsHost,
    port: NonZeroU16,
}

impl ObsEndpoint {
    pub(crate) const fn new(host: ObsHost, port: NonZeroU16) -> Self {
        Self { host, port }
    }

    /// Read host and port fields as the user typed them, once trimmed.
    pub(crate) fn parse(host: &str, port: &str) -> Result<Self, EndpointError> {
        let host = host.parse()?;
        let port = port.parse().map_err(|_| EndpointError::InvalidPort)?;
        Ok(Self::new(host, port))
    }

    pub(crate) const fn host(&self) -> &ObsHost {
        &self.host
    }

    pub(crate) const fn port(&self) -> NonZeroU16 {
        self.port
    }

    /// The identity show workspaces, preflight plans and session records are
    /// filed under.
    pub(crate) fn key(&self) -> EndpointKey {
        EndpointKey(self.to_string())
    }

    /// Host text of a stored `host:port` key, with one bracket pair removed.
    ///
    /// Any stored string is accepted, including one [`FromStr`] rejects. The
    /// split is the same last colon [`FromStr`] uses, and the brackets are
    /// the ones [`ObsHost`]'s parse and [`Display`] own.
    pub(crate) fn stored_host(text: &str) -> Option<&str> {
        let (host, _) = text.rsplit_once(':')?;
        Some(
            host.strip_prefix('[')
                .and_then(|inner| inner.strip_suffix(']'))
                .unwrap_or(host),
        )
    }
}

/// `host:port`, with an IPv6 host in brackets.
impl fmt::Display for ObsEndpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.host, self.port)
    }
}

/// The inverse of [`Display`]: the endpoint key a preflight plan is filed under.
///
/// A scheme such as `ws://` is not part of that key, so it does not parse.
impl FromStr for ObsEndpoint {
    type Err = EndpointError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let (host, port) = text.rsplit_once(':').ok_or(EndpointError::InvalidPort)?;
        Self::parse(host, port)
    }
}

/// The `host:port` text that identifies an endpoint on disk.
///
/// Stored workspace keys and the legacy registry endpoint compare this text
/// exactly, so its spelling must not change for a host that already has
/// one: a different spelling would orphan that host's curation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EndpointKey(String);

impl EndpointKey {
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<EndpointKey> for String {
    fn from(key: EndpointKey) -> Self {
        key.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(host: &str, port: &str) -> Result<String, EndpointError> {
        ObsEndpoint::parse(host, port).map(|endpoint| endpoint.key().into())
    }

    /// How the Settings editor reads a saved host: text that is not a host
    /// is never proven local.
    fn is_loopback(host: &str) -> bool {
        host.parse::<ObsHost>().is_ok_and(|host| host.is_loopback())
    }

    #[test]
    fn stored_host_keeps_the_text_before_the_last_colon() {
        assert_eq!(ObsEndpoint::stored_host("studio:4455"), Some("studio"));
        assert_eq!(ObsEndpoint::stored_host("[::1]:4455"), Some("::1"));
        assert_eq!(
            ObsEndpoint::stored_host("not a host:4455"),
            Some("not a host")
        );
        assert_eq!(ObsEndpoint::stored_host("[::1:4455"), Some("[::1"));
        assert_eq!(ObsEndpoint::stored_host("studio"), None);
    }

    #[test]
    fn an_endpoint_key_parses_back_to_the_endpoint_that_wrote_it() {
        let endpoint = ObsEndpoint::parse("obs.example", "4456").unwrap();
        assert_eq!(endpoint.to_string().parse(), Ok(endpoint));
        assert_eq!(
            "[::1]:4455".parse::<ObsEndpoint>().unwrap().to_string(),
            "[::1]:4455"
        );
        assert!("ws://fixture:4455".parse::<ObsEndpoint>().is_err());
    }

    #[test]
    fn keys_of_canonical_hosts_keep_their_stored_spelling() {
        for (host, port, stored) in [
            ("127.0.0.1", "4455", "127.0.0.1:4455"),
            ("localhost", "4455", "localhost:4455"),
            ("studio.local", "4456", "studio.local:4456"),
            ("obs.example", "4456", "obs.example:4456"),
            ("192.168.1.20", "65535", "192.168.1.20:65535"),
            ("[::1]", "4455", "[::1]:4455"),
            ("[2001:db8::1]", "4455", "[2001:db8::1]:4455"),
        ] {
            assert_eq!(key(host, port).as_deref(), Ok(stored), "{host}");
        }
    }

    #[test]
    fn dns_names_keep_the_spelling_their_stored_key_has() {
        for (host, stored) in [
            ("LOCALHOST", "LOCALHOST:4455"),
            ("localhost.", "localhost.:4455"),
            ("DESKTOP-7H3K2LP", "DESKTOP-7H3K2LP:4455"),
            ("Studio.Local.", "Studio.Local.:4455"),
            ("127.0.0.1.", "127.0.0.1.:4455"),
        ] {
            assert_eq!(key(host, "4455").as_deref(), Ok(stored), "{host}");
        }
    }

    #[test]
    fn dns_names_of_ascii_letters_digits_hyphens_underscores_and_dots_are_accepted() {
        for host in [
            "studio_1",
            "obs-host.example",
            "xn--bcher-kva.example",
            "a.b.c.",
            "0123",
        ] {
            assert_eq!(
                host.parse::<ObsHost>(),
                Ok(ObsHost::Dns(host.to_owned())),
                "{host:?}"
            );
        }
    }

    #[test]
    fn ipv6_addresses_are_keyed_in_brackets() {
        for (host, bracketed) in [("::1", "[::1]:4455"), ("[0:0:0:0:0:0:0:1]", "[::1]:4455")] {
            assert_eq!(key(host, "4455").as_deref(), Ok(bracketed), "{host}");
        }
    }

    #[test]
    fn hosts_that_are_neither_an_ip_nor_a_dns_name_are_refused() {
        assert_eq!(key("", "4455"), Err(EndpointError::EmptyHost));
        for host in [
            ".",
            " studio",
            "stu dio",
            "studio\t",
            "obs/ws",
            "user@studio",
            "studio?x",
            "studio#x",
            "[studio]",
            "studio]",
            "studio:4455",
            "[::1",
            "studio\0",
            "stu\u{7}dio",
            "studio\r\n",
            "stu%64io",
            "stu\\dio",
            "stu+dio",
            "stu=dio",
            "stu\u{a0}dio",
            "stu\u{200b}dio",
            "bücher.example",
        ] {
            assert_eq!(
                key(host, "4455"),
                Err(EndpointError::InvalidHost),
                "{host:?}"
            );
        }
    }

    #[test]
    fn ports_outside_one_to_65535_are_refused() {
        for port in ["0", "65536", "-1", "", " 4455", "port"] {
            assert_eq!(
                key("studio", port),
                Err(EndpointError::InvalidPort),
                "{port:?}"
            );
        }
        assert_eq!(key("studio", "1").as_deref(), Ok("studio:1"));
    }

    #[test]
    fn loopback_names_and_addresses_are_local() {
        for host in [
            "127.0.0.1",
            "127.4.5.6",
            "::1",
            "[::1]",
            "::ffff:127.0.0.1",
            "localhost",
            "LocalHost",
            "localhost.",
        ] {
            assert!(is_loopback(host), "{host} is loopback");
        }
    }

    #[test]
    fn lan_public_and_unresolved_hosts_are_remote() {
        for host in [
            "192.168.1.20",
            "10.0.0.5",
            "0.0.0.0",
            "::",
            "[192.168.1.20]",
            "2001:db8::1",
            "obs.local",
            "studio.localhost",
            "localhost.example.com",
            "127.0.0.1.nip.io",
            " 127.0.0.1",
            "",
        ] {
            assert!(!is_loopback(host), "{host:?} is remote");
        }
    }
}

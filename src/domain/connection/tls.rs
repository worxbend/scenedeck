//! How a saved connection protects the OBS WebSocket.
//!
//! `tls` stays false unless a config sets it. The other fields are ignored
//! while it is false, so an old file that omits them keeps plain `ws://`.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// SHA-256 of a relay certificate, written `sha256:` plus 64 hex digits.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct RelayFingerprint([u8; 32]);

impl RelayFingerprint {
    pub(crate) fn parse(text: &str) -> Result<Self, &'static str> {
        let hex = text
            .strip_prefix("sha256:")
            .filter(|hex| hex.len() == 64 && hex.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .ok_or("relay fingerprint must be sha256: and 64 hex digits")?;
        let mut bytes = [0u8; 32];
        for (index, pair) in hex.as_bytes().chunks(2).enumerate() {
            let pair = std::str::from_utf8(pair).map_err(|_| FINGERPRINT_ERROR)?;
            bytes[index] = u8::from_str_radix(pair, 16).map_err(|_| FINGERPRINT_ERROR)?;
        }
        Ok(Self(bytes))
    }

    pub(crate) fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

const FINGERPRINT_ERROR: &str = "relay fingerprint must be sha256: and 64 hex digits";

impl fmt::Debug for RelayFingerprint {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("sha256:")?;
        for byte in self.0 {
            write!(formatter, "{byte:02x}")?;
        }
        Ok(())
    }
}

impl Serialize for RelayFingerprint {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&format!("{self:?}"))
    }
}

impl<'de> Deserialize<'de> for RelayFingerprint {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).map_err(serde::de::Error::custom)
    }
}

/// Optional TLS material stored on one saved connection.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub(crate) struct ConnectionSecurity {
    /// `wss://` when true. False dials `ws://` and ignores the other fields.
    #[serde(default, skip_serializing_if = "is_false")]
    pub(crate) tls: bool,
    /// PKCS#12 path. Empty means the client presents no certificate.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) client_certificate_file: String,
    /// Environment variable that holds the PKCS#12 password, never the password.
    /// Empty means the PKCS#12 has no password.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) client_certificate_password_env: String,
    /// Leaf pins. Empty keeps the Mozilla trust anchors `obws` uses for `wss://`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) relay_fingerprints: Vec<RelayFingerprint>,
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// PKCS#12 bytes and the password that opens them.
///
/// `Debug` prints a placeholder. There is no `Display`. The password is not
/// the OBS WebSocket password and is not read with `expose`.
#[derive(Clone)]
pub(crate) struct LoadedClientCertificate {
    pkcs12: Vec<u8>,
    password: String,
}

impl LoadedClientCertificate {
    pub(crate) fn new(pkcs12: Vec<u8>, password: String) -> Self {
        Self { pkcs12, password }
    }

    pub(crate) fn pkcs12(&self) -> &[u8] {
        &self.pkcs12
    }

    pub(crate) fn password(&self) -> &str {
        &self.password
    }
}

impl fmt::Debug for LoadedClientCertificate {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("LoadedClientCertificate { .. }")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fingerprint_stores_lowercase_bytes_and_rejects_a_bad_spelling() {
        let hex = "ab".repeat(32);
        let parsed = RelayFingerprint::parse(&format!("sha256:{}", hex.to_uppercase())).unwrap();
        assert_eq!(parsed.as_bytes(), &hex_bytes(&hex));
        assert_eq!(format!("{parsed:?}"), format!("sha256:{hex}"));
        assert!(RelayFingerprint::parse("sha256:abcd").is_err());
        assert!(RelayFingerprint::parse(&format!("sha1:{hex}")).is_err());
        let error = serde_json::from_str::<Vec<RelayFingerprint>>(r#"["not-a-pin"]"#).unwrap_err();
        assert!(!error.to_string().contains("not-a-pin"));
    }

    #[test]
    fn omitted_fields_stay_at_the_plain_websocket_defaults() {
        let security: ConnectionSecurity = serde_json::from_str("{}").unwrap();
        assert_eq!(security, ConnectionSecurity::default());
        assert!(!serde_json::to_string(&security).unwrap().contains("tls"));
    }

    fn hex_bytes(hex: &str) -> [u8; 32] {
        let mut bytes = [0u8; 32];
        for (index, pair) in hex.as_bytes().chunks(2).enumerate() {
            bytes[index] = u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap();
        }
        bytes
    }
}

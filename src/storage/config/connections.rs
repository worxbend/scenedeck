//! Saved OBS endpoints. Credentials are addressed separately by immutable ID.

use serde::{Deserialize, Serialize};

use super::{AppConfig, ObsConfig};
use crate::domain::connection::id::{check_profile, check_profiles, ConnectionId, ProfileError};
use crate::domain::connection::tls::ConnectionSecurity;

/// Whether saving a connection changed the configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SaveOutcome {
    Changed,
    Unchanged,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SavedConnection {
    pub id: ConnectionId,
    pub name: String,
    pub obs: ObsConfig,
    #[serde(flatten, default)]
    pub security: ConnectionSecurity,
}

impl AppConfig {
    /// A fresh or legacy configuration presents its original endpoint as OBS.
    pub(crate) fn connection_profiles(&self) -> Vec<SavedConnection> {
        if self.connections.is_empty() {
            vec![SavedConnection {
                id: self.connection_id.clone(),
                name: "OBS".into(),
                obs: self.obs.clone(),
                security: ConnectionSecurity::default(),
            }]
        } else {
            self.connections.clone()
        }
    }

    pub(in crate::storage::config) fn normalize_connections(&mut self) -> bool {
        let mut changed = false;
        if self.connections.is_empty() {
            self.connections = self.connection_profiles();
            changed = true;
        }
        // Partial legacy configs may omit their schema version. Capture the
        // original default endpoint before any profile edit can redirect it.
        if self.legacy_registry_endpoint.is_none() {
            if let Some(original) = self
                .connections
                .iter()
                .find(|profile| profile.id.is_legacy_default())
            {
                self.legacy_registry_endpoint = original.obs.endpoint_key().map(String::from);
                changed |= self.legacy_registry_endpoint.is_some();
            }
        }
        if let Some(profile) = self
            .connections
            .iter()
            .find(|profile| profile.id == self.connection_id)
        {
            if self.obs != profile.obs {
                self.obs = profile.obs.clone();
                changed = true;
            }
        }
        changed
    }

    /// Persist a new connection or edit its label/endpoint without changing ID.
    /// Refuses a profile that breaks the profile rule or whose endpoint is
    /// not one, and leaves the configuration as it was.
    pub(crate) fn save_connection(
        &mut self,
        profile: SavedConnection,
    ) -> Result<SaveOutcome, ProfileError> {
        check_profile(&profile.id, &profile.name)?;
        profile
            .obs
            .endpoint()
            .map_err(ProfileError::InvalidEndpoint)?;
        let normalized = self.normalize_connections();
        if profile.id == self.connection_id {
            self.obs = profile.obs.clone();
        }
        if let Some(existing) = self
            .connections
            .iter_mut()
            .find(|entry| entry.id == profile.id)
        {
            if *existing == profile {
                return Ok(if normalized {
                    SaveOutcome::Changed
                } else {
                    SaveOutcome::Unchanged
                });
            }
            *existing = profile;
        } else {
            self.connections.push(profile);
        }
        Ok(SaveOutcome::Changed)
    }

    pub(crate) fn select_connection(&mut self, id: &ConnectionId) -> bool {
        let profiles = self.connection_profiles();
        let Some(profile) = profiles.iter().find(|profile| profile.id == *id) else {
            return false;
        };
        if self.connection_id == *id {
            return false;
        }
        self.normalize_connections();
        self.connection_id = profile.id.clone();
        self.obs = profile.obs.clone();
        self.connections = profiles;
        true
    }
}

/// Reject ambiguous credential identities before any profile can be selected.
pub(in crate::storage::config) fn deserialize_connections<'de, D>(
    deserializer: D,
) -> Result<Vec<SavedConnection>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let profiles = Vec::<SavedConnection>::deserialize(deserializer)?;
    // One message names every way the list can fail, so the specific
    // ProfileError adds nothing a reader of the load error could act on.
    check_profiles(
        profiles
            .iter()
            .map(|profile| (&profile.id, profile.name.as_str())),
    )
    .map_err(|_| {
        serde::de::Error::custom(
            "saved connection IDs and names must be nonempty; IDs must be unique",
        )
    })?;
    Ok(profiles)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_endpoint_and_renamed_connection_keep_identity_across_selection() {
        let mut config = AppConfig {
            obs: ObsConfig {
                host: "studio.local".into(),
                port: 4456,
            },
            ..Default::default()
        };
        let original = config.connection_profiles()[0].clone();
        let guest = SavedConnection {
            id: "guest-id".into(),
            name: "Event laptop".into(),
            obs: ObsConfig {
                host: "event.local".into(),
                port: 4455,
            },
            security: ConnectionSecurity::default(),
        };
        assert_eq!(config.save_connection(guest), Ok(SaveOutcome::Changed));
        assert!(config.select_connection(&"guest-id".into()));
        assert_eq!(config.obs.host, "event.local");
        assert_eq!(
            config.save_connection(SavedConnection {
                name: "Streaming PC".into(),
                ..original.clone()
            }),
            Ok(SaveOutcome::Changed)
        );
        assert_eq!(config.connection_id.as_str(), "guest-id");
        assert!(config.select_connection(&original.id));
        assert_eq!(config.obs, original.obs);
        assert_eq!(config.connection_profiles()[0].name, "Streaming PC");
        assert!(!config.select_connection(&"missing".into()));
        let restored: AppConfig =
            serde_json::from_str(&serde_json::to_string(&config).unwrap()).unwrap();
        assert!(restored.connection_id.is_legacy_default());
        assert_eq!(restored.connection_profiles(), config.connection_profiles());
    }

    #[test]
    fn saving_reports_an_unchanged_profile_and_refuses_a_blank_identity_or_name() {
        let mut config = AppConfig::default();
        let original = config.connection_profiles()[0].clone();
        assert_eq!(
            config.save_connection(original.clone()),
            Ok(SaveOutcome::Changed),
            "the first save materializes the presented profile"
        );
        assert_eq!(
            config.save_connection(original.clone()),
            Ok(SaveOutcome::Unchanged)
        );
        for (profile, error) in [
            (
                SavedConnection {
                    id: "".into(),
                    ..original.clone()
                },
                ProfileError::EmptyId,
            ),
            (
                SavedConnection {
                    name: " ".into(),
                    ..original.clone()
                },
                ProfileError::BlankName,
            ),
        ] {
            assert_eq!(config.save_connection(profile), Err(error));
        }
        assert_eq!(config.connection_profiles(), [original]);
    }

    #[test]
    fn duplicate_or_blank_profile_identity_is_not_silently_rebound() {
        for ids in [["same", "same"], ["", "other"]] {
            let profiles: Vec<_> = ids
                .iter()
                .map(|id| SavedConnection {
                    id: (*id).into(),
                    name: "OBS".into(),
                    obs: ObsConfig::default(),
                    security: ConnectionSecurity::default(),
                })
                .collect();
            let mut raw = serde_json::to_value(AppConfig::default()).unwrap();
            raw["connections"] = serde_json::to_value(profiles).unwrap();
            assert!(serde_json::from_value::<AppConfig>(raw).is_err());
        }
    }

    #[test]
    fn a_connection_that_omits_the_tls_keys_keeps_plain_websocket() {
        let saved: SavedConnection = serde_json::from_str(
            r#"{"id":"show","name":"Show","obs":{"host":"obs.example","port":4456}}"#,
        )
        .unwrap();
        assert_eq!(saved.security, ConnectionSecurity::default());
        let again = serde_json::to_string(&saved).unwrap();
        assert!(!again.contains("tls"));
        assert!(!again.contains("client_certificate_file"));
        assert!(!again.contains("client_certificate_password_env"));
        assert!(!again.contains("relay_fingerprints"));
    }
}

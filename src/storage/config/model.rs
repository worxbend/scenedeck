//! Config values stored in `config.json`.

use std::num::NonZeroU16;

use serde::{Deserialize, Serialize};

use super::appearance_dto::ThemePreferenceDto;
use super::connections::{deserialize_connections, SavedConnection};
use crate::domain::appearance::{
    language::Language, preference::ThemePreference, theme::ThemeMode,
};
use crate::domain::audio::mixer::MixerPreference;
use crate::domain::connection::endpoint::{EndpointError, EndpointKey, ObsEndpoint};
use crate::domain::connection::id::ConnectionId;
use crate::domain::outputs::per_output::PerOutput;
use crate::domain::outputs::policy::{ConfirmedActions, OutputSafety};
use crate::domain::program::hotkey::SceneHotkeyConfig;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(from = "AppConfigWire")]
pub struct AppConfig {
    #[serde(default)]
    pub(crate) session_history: crate::domain::reporting::session_report::HistoryPolicy,
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub obs: ObsConfig,
    /// Stable saved-connection identity; display names may change independently.
    #[serde(default = "ConnectionId::legacy_default")]
    pub(crate) connection_id: ConnectionId,
    /// Saved endpoints; passwords live only in the keyring.
    #[serde(default, deserialize_with = "deserialize_connections")]
    pub(crate) connections: Vec<SavedConnection>,
    /// Readiness expectations keyed by saved connection and actual endpoint.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) preflight_plans: Vec<crate::domain::diagnostics::preflight::SavedPreflight>,
    /// Endpoint eligible to adopt the pre-workspace registry once.
    #[serde(default)]
    pub legacy_registry_endpoint: Option<String>,
    #[serde(default)]
    pub live: LiveConfig,
    #[serde(default)]
    pub outputs: OutputConfig,
    #[serde(default)]
    pub appearance: ThemePreference,
    #[serde(default)]
    pub language: Language,
    #[serde(default)]
    pub mixer: MixerPreference,
    /// Live-page scene-switch shortcuts.
    #[serde(default)]
    pub hotkeys: SceneHotkeyConfig,
    /// What the first-run onboarding has already shown this user.
    #[serde(default)]
    pub onboarding: OnboardingConfig,
    #[serde(default, rename = "theme_mode", skip_serializing)]
    pub(crate) legacy_theme_mode: Option<ThemeMode>,
    /// True when deserializing filled a missing custom-CSS path from `path`.
    /// [`super::migrate::apply_migrations`] takes it so that rewrite runs once.
    #[serde(skip)]
    pub(crate) legacy_custom_css_filled: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            session_history: Default::default(),
            version: default_version(),
            obs: ObsConfig::default(),
            connection_id: ConnectionId::legacy_default(),
            connections: Vec::new(),
            preflight_plans: Vec::new(),
            legacy_registry_endpoint: None,
            live: LiveConfig::default(),
            outputs: OutputConfig::default(),
            appearance: ThemePreference::default(),
            language: Language::default(),
            mixer: MixerPreference::default(),
            hotkeys: SceneHotkeyConfig::default(),
            onboarding: OnboardingConfig::default(),
            legacy_theme_mode: None,
            legacy_custom_css_filled: false,
        }
    }
}

/// Deserialize shape of [`AppConfig`].
///
/// Appearance is a DTO so the legacy custom-CSS `path` can fold into the
/// domain value and report whether that fold filled a path. Every other
/// field matches `AppConfig`. A new stored field has to be added here too:
/// `From` fails the build when `AppConfig` grows.
#[derive(Deserialize)]
struct AppConfigWire {
    #[serde(default)]
    session_history: crate::domain::reporting::session_report::HistoryPolicy,
    #[serde(default = "default_version")]
    version: u32,
    #[serde(default)]
    obs: ObsConfig,
    #[serde(default = "ConnectionId::legacy_default")]
    connection_id: ConnectionId,
    #[serde(default, deserialize_with = "deserialize_connections")]
    connections: Vec<SavedConnection>,
    #[serde(default)]
    preflight_plans: Vec<crate::domain::diagnostics::preflight::SavedPreflight>,
    #[serde(default)]
    legacy_registry_endpoint: Option<String>,
    #[serde(default)]
    live: LiveConfig,
    #[serde(default)]
    outputs: OutputConfig,
    #[serde(default)]
    appearance: ThemePreferenceDto,
    #[serde(default)]
    language: Language,
    #[serde(default)]
    mixer: MixerPreference,
    #[serde(default)]
    hotkeys: SceneHotkeyConfig,
    #[serde(default)]
    onboarding: OnboardingConfig,
    #[serde(default, rename = "theme_mode")]
    legacy_theme_mode: Option<ThemeMode>,
}

impl From<AppConfigWire> for AppConfig {
    fn from(wire: AppConfigWire) -> Self {
        let (appearance, legacy_custom_css_filled) = wire.appearance.into_preference();
        Self {
            session_history: wire.session_history,
            version: wire.version,
            obs: wire.obs,
            connection_id: wire.connection_id,
            connections: wire.connections,
            preflight_plans: wire.preflight_plans,
            legacy_registry_endpoint: wire.legacy_registry_endpoint,
            live: wire.live,
            outputs: wire.outputs,
            appearance,
            language: wire.language,
            mixer: wire.mixer,
            hotkeys: wire.hotkeys,
            onboarding: wire.onboarding,
            legacy_theme_mode: wire.legacy_theme_mode,
            legacy_custom_css_filled,
        }
    }
}

/// First-run onboarding state.
///
/// SceneDeck greets a brand-new user with a welcome dialog that points at the
/// Help page. `welcome_shown` records that the greeting has happened, so it
/// only ever interrupts once. It defaults to `false`, which means a config file
/// written before this field existed also gets the greeting exactly once.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnboardingConfig {
    #[serde(default)]
    pub welcome_shown: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObsConfig {
    #[serde(default = "default_obs_host")]
    pub host: String,
    #[serde(default = "default_obs_port")]
    pub port: u16,
}

impl Default for ObsConfig {
    fn default() -> Self {
        Self {
            host: default_obs_host(),
            port: default_obs_port(),
        }
    }
}

impl ObsConfig {
    /// The stored host and port as an endpoint, or why they are not one.
    pub(crate) fn endpoint(&self) -> Result<ObsEndpoint, EndpointError> {
        let port = NonZeroU16::new(self.port).ok_or(EndpointError::InvalidPort)?;
        Ok(ObsEndpoint::new(self.host.parse()?, port))
    }

    /// The workspace identity of the stored endpoint.
    ///
    /// `None` when the stored text is not an endpoint. Connect refuses such
    /// an endpoint, so no workspace or legacy registry can be keyed by it.
    pub(crate) fn endpoint_key(&self) -> Option<EndpointKey> {
        self.endpoint().ok().map(|endpoint| endpoint.key())
    }
}

/// The canonical spelling of `endpoint`, which reads back as the same
/// endpoint.
impl From<&ObsEndpoint> for ObsConfig {
    fn from(endpoint: &ObsEndpoint) -> Self {
        Self {
            host: endpoint.host().to_string(),
            port: endpoint.port().get(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutputConfig {
    #[serde(default)]
    pub confirm_start_stream: bool,
    #[serde(default = "default_confirm_stop_stream")]
    pub confirm_stop_stream: bool,
    #[serde(default)]
    pub confirm_start_recording: bool,
    #[serde(default = "default_confirm_stop_recording")]
    pub confirm_stop_recording: bool,
}

impl Default for OutputConfig {
    fn default() -> Self {
        Self {
            confirm_start_stream: false,
            confirm_stop_stream: true,
            confirm_start_recording: false,
            confirm_stop_recording: true,
        }
    }
}

impl OutputConfig {
    /// The confirmation preferences the output policy reads.
    pub const fn safety(&self) -> OutputSafety {
        OutputSafety::new(PerOutput::new(
            ConfirmedActions {
                start: self.confirm_start_stream,
                stop: self.confirm_stop_stream,
            },
            ConfirmedActions {
                start: self.confirm_start_recording,
                stop: self.confirm_stop_recording,
            },
        ))
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LiveConfig {
    /// Opt-in scene thumbnails; disabled until the local performance budget passes.
    #[serde(default)]
    pub scene_previews: bool,
    /// Legacy, kept on save but ignored: Live shows `SceneRole::Primary` scenes.
    #[serde(default = "default_show_roles")]
    pub show_roles: Vec<String>,
    /// OBS input names shown in the audio mixer.
    #[serde(default)]
    pub audio_inputs: Vec<String>,
    /// Legacy, kept on save but ignored: Live switches `SceneRole::Primary` scenes.
    #[serde(default = "default_allow_switching")]
    pub allow_switching_only: Vec<String>,
}

/// Current on-disk config schema version.  Bump when adding a migration.
pub const CURRENT_VERSION: u32 = 5;

fn default_version() -> u32 {
    CURRENT_VERSION
}
fn default_obs_host() -> String {
    "127.0.0.1".to_string()
}
fn default_obs_port() -> u16 {
    4455
}
fn default_show_roles() -> Vec<String> {
    vec!["primary".to_string()]
}
fn default_allow_switching() -> Vec<String> {
    vec!["primary".to_string()]
}
fn default_confirm_stop_stream() -> bool {
    true
}
fn default_confirm_stop_recording() -> bool {
    true
}

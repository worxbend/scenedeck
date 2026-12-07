//! Application configuration persistence.
//!
//! Stored at `$XDG_CONFIG_HOME/scenedeck/config.json`.
//! Scene curation lives in `show-workspaces.json` (see `storage::show_workspaces`).
//! OBS passwords live in the Secret Service when it is running, and otherwise
//! in a private file (see `storage::secret`). They are not written here.

mod appearance_dto;
mod certificate;
mod connections;
mod load;
mod migrate;
mod model;
mod preflight;
mod save;

pub(crate) use certificate::load_client_certificate;
pub(crate) use connections::SavedConnection;
pub use load::{
    read_config, read_startup_config, ConfigStartupNotice, LoadedConfig, PendingRepair,
};
pub use model::{AppConfig, ObsConfig, OutputConfig, CURRENT_VERSION};
pub use save::write_config;
// Named through `AppConfig.onboarding`. Kept here so callers do not reach into `model`.
#[allow(unused_imports)]
pub use model::OnboardingConfig;

#[cfg(test)]
pub use load::read_config_from_path;
#[cfg(test)]
pub use model::LiveConfig;
#[cfg(test)]
pub use save::write_config_to_path;

#[cfg(test)]
use load::{preserve_if_still_unparsable, read_startup_config_from_path};
#[cfg(test)]
use migrate::apply_migrations;

#[cfg(test)]
mod tests;

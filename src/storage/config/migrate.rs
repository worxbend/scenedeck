//! In-place upgrades of a config this build understands.

use super::model::CURRENT_VERSION;
use super::AppConfig;

/// Run every migration step over a freshly parsed config.
///
/// Returns `true` if any step changed something, so the caller re-persists.
///
/// Each step is bound to its own local and the results are combined
/// afterwards, rather than being chained with `||`. `||` stops evaluating at
/// the first `true`, so a version bump used to skip the stylesheet step and
/// the rewrite then dropped the legacy `path` key.
///
/// The fold happens in the appearance DTO while deserializing. The flag is
/// true only when that fold filled a missing light or dark path. Taking it
/// means a second pass does not ask for another rewrite.
///
/// Only configs at or below `CURRENT_VERSION` reach this: a newer one is
/// read by `load_newer_config`, which never migrates.
pub(in crate::storage::config) fn apply_migrations(config: &mut AppConfig) -> bool {
    let version_changed = migrate(config);
    let custom_css_changed = std::mem::take(&mut config.legacy_custom_css_filled);
    let connections_changed = config.normalize_connections();
    version_changed || custom_css_changed || connections_changed
}

/// The last named arm writes 5. Raising `CURRENT_VERSION` fails this until
/// that arm and its step move with it.
const _: [(); 5] = [(); CURRENT_VERSION as usize];

/// Upgrade an older config in place.  Returns `true` if anything changed
/// (so the caller can re-persist).  Each arm handles one version step.
fn migrate(config: &mut AppConfig) -> bool {
    let mut changed = false;
    while config.version < CURRENT_VERSION {
        match config.version {
            0 | 1 => {
                if let Some(mode) = config.legacy_theme_mode.take() {
                    config.appearance.mode = mode;
                }
                config.version = 2;
                changed = true;
            }
            2 => {
                // The first-run welcome dialog is for people meeting
                // SceneDeck for the first time, not for people who have
                // been using it and just upgraded.  A config file that
                // already exists means the user is neither new nor in
                // need of being interrupted, so the greeting is marked
                // as already given.
                config.onboarding.welcome_shown = true;
                config.version = 3;
                changed = true;
            }
            3 => {
                config.legacy_registry_endpoint = config.obs.endpoint_key().map(String::from);
                config.version = 4;
                changed = true;
            }
            4 => {
                config.version = 5;
                changed = true;
            }
            // A version this build does not know how to step stays put.
            // Returning, rather than bumping, keeps the loop from spinning.
            _ => return changed,
        }
    }
    changed
}

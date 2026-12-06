//! On-disk appearance. The legacy `path` key lives only here.

use std::path::PathBuf;

use serde::Deserialize;

use crate::domain::appearance::custom_css::CustomCssPreference;
use crate::domain::appearance::density::UiDensity;
use crate::domain::appearance::motion::MotionLevel;
use crate::domain::appearance::preference::ThemePreference;
use crate::domain::appearance::theme::{ThemeId, ThemeMode};

/// The whole theme preference, because `custom_css` is embedded in it.
///
/// A DTO of only the stylesheet could not read `path`: the domain value is
/// what `AppConfig` would otherwise deserialize, and that value no longer
/// carries a file-format alias.
#[derive(Debug, Clone, Deserialize)]
pub(in crate::storage::config) struct ThemePreferenceDto {
    #[serde(default)]
    mode: ThemeMode,
    #[serde(default = "default_selected_theme", rename = "theme")]
    selected_theme: Option<ThemeId>,
    #[serde(default)]
    ui_density: UiDensity,
    #[serde(default)]
    motion: MotionLevel,
    #[serde(default)]
    custom_css: CustomCssDto,
}

impl Default for ThemePreferenceDto {
    fn default() -> Self {
        Self {
            mode: ThemeMode::System,
            selected_theme: default_selected_theme(),
            ui_density: UiDensity::Comfortable,
            motion: MotionLevel::default(),
            custom_css: CustomCssDto::default(),
        }
    }
}

impl ThemePreferenceDto {
    /// Fold `path` into missing light and dark paths.
    ///
    /// `changed` is true only when the fold filled a path. A legacy path is
    /// dropped when both paths already exist, and that drop does not ask for
    /// a rewrite.
    pub(in crate::storage::config) fn into_preference(self) -> (ThemePreference, bool) {
        let (custom_css, changed) = self.custom_css.fold();
        (
            ThemePreference {
                mode: self.mode,
                selected_theme: self.selected_theme,
                ui_density: self.ui_density,
                motion: self.motion,
                custom_css,
            },
            changed,
        )
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
struct CustomCssDto {
    #[serde(default)]
    enabled: bool,
    #[serde(default)]
    light_path: Option<PathBuf>,
    #[serde(default)]
    dark_path: Option<PathBuf>,
    #[serde(default, rename = "path")]
    legacy_path: Option<PathBuf>,
}

impl CustomCssDto {
    fn fold(mut self) -> (CustomCssPreference, bool) {
        let Some(path) = self.legacy_path.take() else {
            return (self.into_preference(), false);
        };
        let mut changed = false;
        if self.light_path.is_none() {
            self.light_path = Some(path.clone());
            changed = true;
        }
        if self.dark_path.is_none() {
            self.dark_path = Some(path);
            changed = true;
        }
        (self.into_preference(), changed)
    }

    fn into_preference(self) -> CustomCssPreference {
        CustomCssPreference {
            enabled: self.enabled,
            light_path: self.light_path,
            dark_path: self.dark_path,
        }
    }
}

fn default_selected_theme() -> Option<ThemeId> {
    Some(ThemeId::new(ThemeId::DEFAULT))
}

#[cfg(test)]
mod tests {
    use super::super::migrate::apply_migrations;
    use crate::storage::config::AppConfig;

    fn load(appearance: &str) -> AppConfig {
        serde_json::from_str(&format!(r#"{{"appearance":{appearance}}}"#)).unwrap()
    }

    #[test]
    fn legacy_custom_css_path_migrates_to_light_and_dark_paths() {
        let mut config = load(r#"{"custom_css":{"enabled":true,"path":"/tmp/scenedeck.css"}}"#);
        assert!(config.legacy_custom_css_filled);
        assert!(apply_migrations(&mut config));
        assert!(!config.legacy_custom_css_filled);
        assert_eq!(
            config.appearance.custom_css.light_path.as_deref(),
            Some(std::path::Path::new("/tmp/scenedeck.css"))
        );
        assert_eq!(
            config.appearance.custom_css.dark_path.as_deref(),
            Some(std::path::Path::new("/tmp/scenedeck.css"))
        );
        // The first pass already materialized connections, so only the
        // stylesheet flag could still ask for a rewrite, and it was taken.
        assert!(!apply_migrations(&mut config));

        let both = load(
            r#"{"custom_css":{"path":"/tmp/legacy.css","light_path":"/tmp/light.css","dark_path":"/tmp/dark.css"}}"#,
        );
        assert!(!both.legacy_custom_css_filled);
        assert_eq!(
            both.appearance.custom_css.light_path.as_deref(),
            Some(std::path::Path::new("/tmp/light.css"))
        );
        assert_eq!(
            both.appearance.custom_css.dark_path.as_deref(),
            Some(std::path::Path::new("/tmp/dark.css"))
        );

        let dark_missing =
            load(r#"{"custom_css":{"path":"/tmp/legacy.css","light_path":"/tmp/light.css"}}"#);
        assert!(dark_missing.legacy_custom_css_filled);
        assert_eq!(
            dark_missing.appearance.custom_css.light_path.as_deref(),
            Some(std::path::Path::new("/tmp/light.css"))
        );
        assert_eq!(
            dark_missing.appearance.custom_css.dark_path.as_deref(),
            Some(std::path::Path::new("/tmp/legacy.css"))
        );

        let light_missing =
            load(r#"{"custom_css":{"path":"/tmp/legacy.css","dark_path":"/tmp/dark.css"}}"#);
        assert!(light_missing.legacy_custom_css_filled);
        assert_eq!(
            light_missing.appearance.custom_css.light_path.as_deref(),
            Some(std::path::Path::new("/tmp/legacy.css"))
        );
        assert_eq!(
            light_missing.appearance.custom_css.dark_path.as_deref(),
            Some(std::path::Path::new("/tmp/dark.css"))
        );
    }
}

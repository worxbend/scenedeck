//! The persisted appearance preference: theme, density, motion and custom CSS.

use super::motion::MotionLevel;
use super::theme::{ThemeId, ThemeMode, DEFAULT_THEME_ID};
use crate::domain::kernel::string_enum::string_enum_serde;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UiDensity {
    Compact,
    #[default]
    Comfortable,
}

impl UiDensity {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Compact => "compact",
            Self::Comfortable => "comfortable",
        }
    }
}

impl std::str::FromStr for UiDensity {
    /// Parsing never fails: unknown persisted values fall back to `Comfortable`.
    type Err = std::convert::Infallible;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s {
            "compact" => Self::Compact,
            _ => Self::Comfortable,
        })
    }
}

string_enum_serde!(UiDensity);

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CustomCssPreference {
    #[serde(default)]
    pub(crate) enabled: bool,
    #[serde(default)]
    pub(crate) light_path: Option<PathBuf>,
    #[serde(default)]
    pub(crate) dark_path: Option<PathBuf>,
    #[serde(default, rename = "path", skip_serializing)]
    legacy_path: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ThemePreference {
    #[serde(default)]
    pub(crate) mode: ThemeMode,
    #[serde(default = "default_selected_theme", rename = "theme")]
    pub(crate) selected_theme: Option<ThemeId>,
    #[serde(default)]
    pub(crate) ui_density: UiDensity,
    /// How much animation the interface may use. See [`MotionLevel`].
    #[serde(default)]
    pub(crate) motion: MotionLevel,
    #[serde(default)]
    pub(crate) custom_css: CustomCssPreference,
}

impl Default for ThemePreference {
    fn default() -> Self {
        Self {
            mode: ThemeMode::System,
            selected_theme: default_selected_theme(),
            ui_density: UiDensity::Comfortable,
            motion: MotionLevel::default(),
            custom_css: CustomCssPreference::default(),
        }
    }
}

impl ThemePreference {
    pub(crate) fn selected_theme_id(&self) -> &str {
        self.selected_theme
            .as_ref()
            .map(ThemeId::as_str)
            .unwrap_or(DEFAULT_THEME_ID)
    }

    pub(crate) fn custom_css_enabled(&self) -> bool {
        self.custom_css.enabled
    }

    pub(crate) fn custom_css_path(&self) -> Option<&PathBuf> {
        self.custom_css
            .light_path
            .as_ref()
            .or(self.custom_css.dark_path.as_ref())
            .or(self.custom_css.legacy_path.as_ref())
    }

    pub(crate) fn custom_css_path_for_mode(&self, mode: ThemeMode) -> Option<&PathBuf> {
        match mode {
            ThemeMode::Light => self
                .custom_css
                .light_path
                .as_ref()
                .or(self.custom_css.legacy_path.as_ref()),
            ThemeMode::Dark => self
                .custom_css
                .dark_path
                .as_ref()
                .or(self.custom_css.legacy_path.as_ref()),
            ThemeMode::System => self.custom_css_path(),
        }
    }

    pub(crate) fn migrate_legacy_custom_css_path(&mut self) -> bool {
        let Some(path) = self.custom_css.legacy_path.take() else {
            return false;
        };

        let mut changed = false;
        if self.custom_css.light_path.is_none() {
            self.custom_css.light_path = Some(path.clone());
            changed = true;
        }
        if self.custom_css.dark_path.is_none() {
            self.custom_css.dark_path = Some(path);
            changed = true;
        }
        changed
    }
}

fn default_selected_theme() -> Option<ThemeId> {
    Some(ThemeId::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_ui_density_falls_back_to_comfortable() {
        let density: UiDensity = serde_json::from_str("\"future-density\"").unwrap();

        assert_eq!(density, UiDensity::Comfortable);
    }

    #[test]
    fn theme_preference_uses_default_theme() {
        let preference: ThemePreference = serde_json::from_str("{}").unwrap();

        assert_eq!(preference.mode, ThemeMode::System);
        assert_eq!(preference.selected_theme_id(), "adwaita-default");
        assert_eq!(preference.ui_density, UiDensity::Comfortable);
        assert_eq!(preference.motion, MotionLevel::Full);
        assert!(!preference.custom_css_enabled());
    }

    #[test]
    fn legacy_custom_css_path_migrates_to_light_and_dark_paths() {
        let mut preference: ThemePreference = serde_json::from_str(
            r#"{
              "custom_css": {
                "enabled": true,
                "path": "/tmp/scenedeck.css"
              }
            }"#,
        )
        .unwrap();

        assert!(preference.migrate_legacy_custom_css_path());
        assert_eq!(
            preference.custom_css.light_path.as_deref(),
            Some(std::path::Path::new("/tmp/scenedeck.css"))
        );
        assert_eq!(
            preference.custom_css.dark_path.as_deref(),
            Some(std::path::Path::new("/tmp/scenedeck.css"))
        );
    }
}

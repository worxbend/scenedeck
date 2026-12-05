//! Color mode and the selected theme.

use crate::domain::kernel::string_enum::string_enum;
use serde::{Deserialize, Serialize};

string_enum! {
    /// Whether the interface follows the desktop color scheme or pins one.
    pub(crate) enum ThemeMode default System {
        System => "system",
        Light => "light",
        Dark => "dark",
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ThemeId(String);

impl ThemeId {
    /// Theme the app falls back to when no selection has been persisted.
    pub(crate) const DEFAULT: &'static str = "adwaita-default";

    pub(crate) fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

impl Default for ThemeId {
    fn default() -> Self {
        Self::new(Self::DEFAULT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_theme_mode_falls_back_to_system() {
        assert_eq!("unexpected".parse::<ThemeMode>(), Ok(ThemeMode::System));
    }

    #[test]
    fn serializes_as_lowercase_config_value() {
        assert_eq!(serde_json::to_string(&ThemeMode::Dark).unwrap(), "\"dark\"");
    }

    #[test]
    fn deserializes_unknown_config_value_as_system() {
        let mode: ThemeMode = serde_json::from_str("\"future-mode\"").unwrap();

        assert_eq!(mode, ThemeMode::System);
    }

    #[test]
    fn default_theme_serializes_as_its_spelling() {
        assert_eq!(ThemeId::default().as_str(), ThemeId::DEFAULT);
        assert_eq!(
            serde_json::to_string(&ThemeId::default()).unwrap(),
            "\"adwaita-default\""
        );
    }
}

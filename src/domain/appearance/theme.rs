//! Color mode and the selected theme.

use crate::domain::kernel::string_enum::string_enum_serde;
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeMode {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}

impl std::str::FromStr for ThemeMode {
    /// Parsing never fails: unknown persisted values fall back to `System`.
    type Err = std::convert::Infallible;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s {
            "light" => Self::Light,
            "dark" => Self::Dark,
            _ => Self::System,
        })
    }
}

string_enum_serde!(ThemeMode);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ThemeId(pub(crate) String);

/// Theme the app falls back to when no selection has been persisted.
pub(crate) const DEFAULT_THEME_ID: &str = "adwaita-default";

impl ThemeId {
    pub(crate) fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

impl Default for ThemeId {
    fn default() -> Self {
        Self::new(DEFAULT_THEME_ID)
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
}

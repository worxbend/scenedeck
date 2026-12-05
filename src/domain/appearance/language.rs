//! The UI language preference.

use crate::domain::kernel::string_enum::string_enum_serde;

/// UI language preference. `System` follows the desktop locale; every other
/// variant pins the UI to a locale regardless of the desktop locale. Each
/// pinned locale has its own shipped translation, except `EnGb`, which has
/// no catalog of its own and reads the English one.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Language {
    #[default]
    System,
    En,
    EnGb,
    De,
    DeCh,
    Es,
    It,
    Pl,
    PtPt,
    Uk,
}

impl Language {
    /// All selectable languages in the order they should appear in the
    /// Settings language picker, `System` first.
    pub(crate) const ALL: [Self; 10] = [
        Self::System,
        Self::En,
        Self::EnGb,
        Self::De,
        Self::DeCh,
        Self::Es,
        Self::It,
        Self::Pl,
        Self::PtPt,
        Self::Uk,
    ];

    /// Persisted config value.
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::En => "en",
            Self::EnGb => "en-gb",
            Self::De => "de",
            Self::DeCh => "de-ch",
            Self::Es => "es",
            Self::It => "it",
            Self::Pl => "pl",
            Self::PtPt => "pt-pt",
            Self::Uk => "uk",
        }
    }

    /// Fluent/BCP-47 locale tag to request from the loader, or `None` for
    /// `System`, meaning "use the desktop locale".
    pub(crate) const fn locale_tag(self) -> Option<&'static str> {
        match self {
            Self::System => None,
            Self::En => Some("en"),
            Self::EnGb => Some("en-GB"),
            Self::De => Some("de"),
            Self::DeCh => Some("de-CH"),
            Self::Es => Some("es"),
            Self::It => Some("it"),
            Self::Pl => Some("pl"),
            Self::PtPt => Some("pt-PT"),
            Self::Uk => Some("uk"),
        }
    }
}

impl std::str::FromStr for Language {
    /// Parsing never fails: unknown persisted values fall back to `System`.
    type Err = std::convert::Infallible;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s {
            "en" => Self::En,
            "en-gb" => Self::EnGb,
            "de" => Self::De,
            "de-ch" => Self::DeCh,
            "es" => Self::Es,
            "it" => Self::It,
            "pl" => Self::Pl,
            "pt-pt" => Self::PtPt,
            "uk" => Self::Uk,
            _ => Self::System,
        })
    }
}

string_enum_serde!(Language);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_language_falls_back_to_system() {
        assert_eq!("xx".parse::<Language>(), Ok(Language::System));
    }

    #[test]
    fn language_round_trips_through_persisted_string() {
        for language in Language::ALL {
            assert_eq!(language.as_str().parse::<Language>(), Ok(language));
        }
    }

    #[test]
    fn language_serializes_as_persisted_string() {
        assert_eq!(serde_json::to_string(&Language::DeCh).unwrap(), "\"de-ch\"");
    }

    #[test]
    fn system_language_has_no_locale_tag() {
        assert_eq!(Language::System.locale_tag(), None);
        assert_eq!(Language::PtPt.locale_tag(), Some("pt-PT"));
    }
}

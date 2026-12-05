//! The UI language preference.

use crate::domain::kernel::string_enum::string_enum;

string_enum! {
    /// UI language preference. `System` follows the desktop locale; every other
    /// variant pins the UI to a locale regardless of the desktop locale. Each
    /// pinned locale has its own shipped translation, except `EnGb`, which has
    /// no catalog of its own and reads the English one.
    ///
    /// Declared in the order the Settings language picker lists them,
    /// `System` first.
    pub(crate) enum Language default System {
        System => "system",
        En => "en",
        EnGb => "en-gb",
        De => "de",
        DeCh => "de-ch",
        Es => "es",
        It => "it",
        Pl => "pl",
        PtPt => "pt-pt",
        Uk => "uk",
    }
}

impl Language {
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

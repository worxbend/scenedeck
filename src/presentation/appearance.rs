//! Labels for the Appearance context: the interface language.

use i18n_embed_fl::fl;

use crate::domain::appearance::language::Language;
use crate::infra::i18n::LANGUAGE_LOADER;

/// Name shown in the Settings language picker: the language's own
/// autonym so a user can find their language regardless of the UI's
/// current language. The system-following entry has no autonym — it is
/// UI copy like any other and goes through Fluent.
pub(crate) fn language_display_name(language: Language) -> String {
    match language {
        Language::System => fl!(LANGUAGE_LOADER, "language-system-default"),
        Language::En => "English".to_string(),
        Language::EnGb => "English (UK)".to_string(),
        Language::De => "Deutsch".to_string(),
        Language::DeCh => "Deutsch (Schweiz)".to_string(),
        Language::Es => "Español".to_string(),
        Language::It => "Italiano".to_string(),
        Language::Pl => "Polski".to_string(),
        Language::PtPt => "Português (Portugal)".to_string(),
        Language::Uk => "Українська".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::infra::i18n::Localizations;

    /// The picker and the shipped bundles name the same locales. `en-GB` is
    /// the one pinned language without a bundle of its own: it negotiates to
    /// the `en` fallback.
    #[test]
    fn every_pinned_language_has_a_bundle_and_every_bundle_is_pickable() {
        let shipped: BTreeSet<String> = Localizations::iter()
            .filter_map(|path| path.split_once('/').map(|(locale, _)| locale.to_string()))
            .collect();
        let pinned: BTreeSet<String> = Language::ALL
            .into_iter()
            .filter(|language| *language != Language::EnGb)
            .filter_map(Language::locale_tag)
            .map(String::from)
            .collect();

        assert_eq!(pinned, shipped);
    }
}

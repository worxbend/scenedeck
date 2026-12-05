//! Fluent-based localization shared by the UI and presentation layers.
//!
//! The `.ftl` catalogs under `i18n/` are compiled into the binary (see
//! [`loader`]), so SceneDeck ships as a single self-contained executable
//! with no runtime translation files. Every [`fl!`](crate::fl) call reads
//! from the shared [`LANGUAGE_LOADER`]. It starts with only the `en`
//! fallback selected; [`init`] selects the user's locales.

use std::sync::LazyLock;

mod loader;
mod macros;
mod negotiate;

use loader::Loader;

/// Shared Fluent loader used by every `fl!()` call site.
///
/// It resolves messages from the `en` fallback until [`init`] runs, so
/// `fl!()` works in unit tests that never call `init`.
pub(crate) static LANGUAGE_LOADER: LazyLock<Loader> = LazyLock::new(Loader::new);

/// Select the active locales for [`LANGUAGE_LOADER`] from a BCP 47 locale
/// tag. Called once at startup after config is read, and again immediately
/// when the user changes the language in Settings.
///
/// `None` requests the desktop locale; a tag pins that shipped locale and
/// the related ones (`de-AT` selects `de`, then `de-CH`). The caller derives
/// the tag from its own language preference, so this module stays a leaf
/// that depends on no application layer. The `en` fallback is always
/// selected, so a message missing from a translation still resolves to
/// English.
pub(crate) fn init(locale_tag: Option<&str>) {
    let requested = negotiate::requested_locales(locale_tag, |name| std::env::var(name).ok());
    LANGUAGE_LOADER.select(&requested);
}

/// `(locale, .ftl text)` for every shipped catalog, the `en` fallback first.
#[cfg(test)]
pub(crate) fn shipped_catalogs() -> impl Iterator<Item = (&'static str, &'static str)> {
    loader::catalog_sources().map(|source| (source.locale, source.text))
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod plural_tests;

#[cfg(test)]
mod sentence_case_tests;

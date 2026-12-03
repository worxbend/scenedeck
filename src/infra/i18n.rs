//! Fluent-based localization loader shared by the UI layer.
//!
//! `.ftl` resources under `i18n/` are embedded into the binary at compile
//! time (see `i18n.toml` and [`Localizations`]), so SceneDeck ships as a
//! single self-contained executable with no runtime translation files.
//! Every `fl!()` call site reads from the shared [`LANGUAGE_LOADER`], which
//! [`init`] populates once at startup from the locale tag of the user's
//! language preference, falling back to the desktop locale, then to `en`.

use std::sync::LazyLock;

use i18n_embed::{
    fluent::{fluent_language_loader, FluentLanguageLoader},
    DesktopLanguageRequester, LanguageLoader,
};
use rust_embed::RustEmbed;

/// Fluent `.ftl` resources embedded into the binary at compile time.
#[derive(RustEmbed)]
#[folder = "i18n/"]
pub(crate) struct Localizations;

/// Shared Fluent loader used by every `fl!()` call site in the UI layer.
///
/// Eagerly loads the `en` fallback bundle as soon as it is first accessed, so
/// `fl!()` calls resolve correctly even before [`init`] runs (e.g. in unit
/// tests that never call `init`).
pub(crate) static LANGUAGE_LOADER: LazyLock<FluentLanguageLoader> = LazyLock::new(|| {
    let loader = fluent_language_loader!();
    if let Err(err) = loader.load_languages(&Localizations, &[loader.fallback_language().clone()]) {
        tracing::error!(%err, "failed to load the en fallback locale");
    }
    disable_isolating_marks(&loader);
    loader
});

/// Fluent wraps interpolated arguments in bidi isolation marks by default;
/// disable that so GTK labels and tests see plain text. Every bundle
/// (re)load replaces the loader's internal Fluent bundles with fresh ones
/// that reset this to Fluent's default, so this must be re-applied after
/// every [`FluentLanguageLoader::load_languages`] / [`i18n_embed::select`]
/// call, not just once at construction.
fn disable_isolating_marks(loader: &FluentLanguageLoader) {
    loader.set_use_isolating(false);
}

fn is_c_locale(value: &str) -> bool {
    matches!(
        value.split(['.', '@']).next().unwrap_or(value),
        "C" | "POSIX"
    )
}

fn desktop_requests_c_locale() -> bool {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .find_map(|name| std::env::var(name).ok().filter(|value| !value.is_empty()))
        .is_some_and(|value| is_c_locale(&value))
}

/// Select the active locale for [`LANGUAGE_LOADER`] from a BCP 47 locale
/// tag. Called once at startup after config is read, and again immediately
/// when the user changes the language in Settings.
///
/// `None` requests the desktop locale; a tag pins that exact shipped locale.
/// The caller derives the tag from its own language preference, so this
/// module stays a leaf that depends on no application layer.
/// [`i18n_embed::select`] always loads the `en` fallback alongside the
/// requested locale, so lookups for a message missing from a translation
/// still resolve to English rather than the raw message id.
pub(crate) fn init(locale_tag: Option<&str>) {
    let requested = match locale_tag {
        Some(tag) => tag.parse().map(|id| vec![id]).unwrap_or_else(|err| {
            tracing::warn!(%err, tag, "invalid locale tag, using system locale");
            DesktopLanguageRequester::requested_languages()
        }),
        // `C`, `C.UTF-8`, and `POSIX` deliberately request untranslated
        // messages, but `DesktopLanguageRequester` tries to parse them as BCP
        // 47 language tags and logs an error. Select the English fallback
        // directly for those standard process locales.
        None if desktop_requests_c_locale() => vec![LANGUAGE_LOADER.fallback_language().clone()],
        None => DesktopLanguageRequester::requested_languages(),
    };

    if let Err(err) = i18n_embed::select(&*LANGUAGE_LOADER, &Localizations, &requested) {
        tracing::warn!(%err, "failed to select locale, falling back to en");
    }
    disable_isolating_marks(&LANGUAGE_LOADER);
}

#[cfg(test)]
mod tests;

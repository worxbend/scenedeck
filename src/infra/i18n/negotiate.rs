//! Which shipped catalogs a locale request selects.
//!
//! The desktop locale is read from `LANGUAGE`, `LC_ALL`, `LC_MESSAGES` and
//! `LANG` in that order, as gettext and the `sys-locale` crate read them, and
//! matched against the catalogs with fluent-langneg's filtering strategy.

use fluent_langneg::{negotiate_languages, NegotiationStrategy};
use unic_langid::LanguageIdentifier;

/// The single-locale variables, most specific first. `LANGUAGE` is read
/// separately because it holds a colon-separated list.
const LOCALE_VARIABLES: [&str; 3] = ["LC_ALL", "LC_MESSAGES", "LANG"];

/// The locales to request, most preferred first.
///
/// A tag pins that locale. `None`, or a tag that does not parse, requests the
/// desktop locales from `variable`, which reads one environment variable.
/// A desktop running in the C or POSIX locale requests nothing, so only the
/// fallback catalog is selected.
pub(super) fn requested_locales(
    locale_tag: Option<&str>,
    variable: impl Fn(&str) -> Option<String>,
) -> Vec<LanguageIdentifier> {
    match locale_tag {
        Some(tag) => tag
            .parse()
            .map(|locale| vec![locale])
            .unwrap_or_else(|err| {
                tracing::warn!(%err, tag, "invalid locale tag, using system locale");
                desktop_locales(&variable)
            }),
        // `C`, `C.UTF-8` and `POSIX` ask for untranslated messages; they are
        // not language tags.
        None if desktop_uses_c_locale(&variable) => Vec::new(),
        None => desktop_locales(&variable),
    }
}

/// The catalogs `requested` selects, most preferred first. `fallback` is
/// appended unless a request already selected it. One request may match
/// several catalogs: `de-AT` selects `de` and then `de-CH`.
pub(super) fn negotiate<'a, C>(
    requested: &[LanguageIdentifier],
    catalogs: &'a [C],
    fallback: Option<&'a C>,
) -> Vec<&'a C>
where
    C: AsRef<LanguageIdentifier> + PartialEq,
{
    negotiate_languages(
        requested,
        catalogs,
        fallback,
        NegotiationStrategy::Filtering,
    )
}

pub(super) fn is_c_locale(value: &str) -> bool {
    matches!(
        value.split(['.', '@']).next().unwrap_or(value),
        "C" | "POSIX"
    )
}

fn desktop_uses_c_locale(variable: &impl Fn(&str) -> Option<String>) -> bool {
    LOCALE_VARIABLES
        .into_iter()
        .find_map(|name| non_empty(variable, name))
        .is_some_and(|value| is_c_locale(&value))
}

fn desktop_locales(variable: &impl Fn(&str) -> Option<String>) -> Vec<LanguageIdentifier> {
    desktop_tags(variable)
        .into_iter()
        .filter_map(|tag| {
            tag.parse()
                .inspect_err(|err| tracing::warn!(%err, tag, "ignoring unparsable desktop locale"))
                .ok()
        })
        .collect()
}

/// The desktop locales as BCP 47 tags, most preferred first, without
/// duplicates.
fn desktop_tags(variable: &impl Fn(&str) -> Option<String>) -> Vec<String> {
    let mut candidates = Vec::new();
    if let Some(list) = non_empty(variable, "LANGUAGE") {
        candidates.extend(list.split(':').map(posix_to_bcp47));
    }
    candidates.extend(
        LOCALE_VARIABLES
            .into_iter()
            .filter_map(|name| non_empty(variable, name))
            .map(|value| posix_to_bcp47(&value)),
    );

    let mut tags = Vec::new();
    for tag in candidates {
        if !tags.contains(&tag) {
            tags.push(tag);
        }
    }
    tags
}

fn non_empty(variable: &impl Fn(&str) -> Option<String>, name: &str) -> Option<String> {
    variable(name).filter(|value| !value.is_empty())
}

/// `de_CH.UTF-8@euro` becomes `de-CH`: the encoding and modifier go, and the
/// POSIX separator becomes the BCP 47 one.
fn posix_to_bcp47(locale: &str) -> String {
    locale
        .chars()
        .take_while(|&character| character != '.' && character != '@')
        .map(|character| if character == '_' { '-' } else { character })
        .collect()
}

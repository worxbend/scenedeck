use super::*;
use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::FluentResource;
use i18n_embed::unic_langid::LanguageIdentifier;
use i18n_embed_fl::fl;
use std::collections::{BTreeMap, BTreeSet};

const SMOKE_MESSAGE: &str = "i18n-loader-smoke-test";

/// `(locale, .ftl text)` for every bundle embedded in the binary, read from
/// the same assets the loader reads, so a new locale directory is covered
/// without a hand-written list.
fn embedded_bundles() -> Vec<(String, String)> {
    let mut bundles: Vec<_> = Localizations::iter()
        .map(|path| {
            let (locale, _) = path
                .split_once('/')
                .unwrap_or_else(|| panic!("embedded {path} is not <locale>/<file>"));
            let file = Localizations::get(&path)
                .unwrap_or_else(|| panic!("embedded {path} is listed but not readable"));
            let text = String::from_utf8(file.data.into_owned())
                .unwrap_or_else(|error| panic!("embedded {path} is not utf-8: {error}"));
            (locale.to_string(), text)
        })
        .collect();
    bundles.sort();
    bundles
}

/// Build `locale`'s Fluent bundle as the loader does and fail on any parse
/// or add-resource error. The loader only logs those and keeps the entries
/// that parsed, so a broken translation would ship as partial English.
fn bundle_without_errors(locale: &str, text: &str) -> FluentBundle<FluentResource> {
    let language: LanguageIdentifier = locale
        .parse()
        .unwrap_or_else(|error| panic!("bundle directory {locale} is not a locale tag: {error}"));
    // i18n-embed strips CRLF before parsing; do the same so this sees what it sees.
    let resource = FluentResource::try_new(text.replace("\r\n", "\n"))
        .unwrap_or_else(|(_, errors)| panic!("locale {locale} does not parse: {errors:?}"));
    let mut bundle = FluentBundle::new_concurrent(vec![language]);
    bundle.set_use_isolating(false);
    bundle
        .add_resource(resource)
        .unwrap_or_else(|errors| panic!("locale {locale} does not load: {errors:?}"));
    bundle
}

fn smoke_text(locale: &str, bundle: &FluentBundle<FluentResource>) -> String {
    let pattern = bundle
        .get_message(SMOKE_MESSAGE)
        .and_then(|message| message.value())
        .unwrap_or_else(|| panic!("locale {locale} has no {SMOKE_MESSAGE} value"));
    let mut errors = Vec::new();
    let text = bundle
        .format_pattern(pattern, None, &mut errors)
        .into_owned();
    assert!(errors.is_empty(), "locale {locale}: {errors:?}");
    text
}

fn message_ids(resource: &str) -> BTreeSet<&str> {
    resource
        .lines()
        .filter_map(|line| {
            let line = line.trim_end();
            if line.starts_with([' ', '\t', '#', '-']) {
                return None;
            }

            line.split_once('=')
                .map(|(id, _)| id.trim())
                .filter(|id| !id.is_empty())
        })
        .collect()
}

fn message_variables(resource: &str) -> BTreeMap<String, BTreeSet<String>> {
    let mut variables = BTreeMap::<String, BTreeSet<String>>::new();
    let mut current_id = None;

    for line in resource.lines() {
        let trimmed = line.trim_end();
        if !trimmed.starts_with([' ', '\t', '#', '-']) {
            current_id = trimmed
                .split_once('=')
                .map(|(id, _)| id.trim().to_string())
                .filter(|id| !id.is_empty());
        }

        let Some(id) = &current_id else {
            continue;
        };
        let entry = variables.entry(id.clone()).or_default();
        let mut remainder = trimmed;
        while let Some(dollar) = remainder.find('$') {
            remainder = &remainder[dollar + 1..];
            let length = remainder
                .chars()
                .take_while(|character| {
                    character.is_ascii_alphanumeric() || matches!(character, '_' | '-')
                })
                .map(char::len_utf8)
                .sum();
            if length == 0 {
                continue;
            }
            entry.insert(remainder[..length].to_string());
            remainder = &remainder[length..];
        }
    }

    variables
}

#[test]
fn resolves_english_fallback_message() {
    // Deliberately does not call `init()`: LANGUAGE_LOADER eagerly loads
    // `en` on first access, and `init()` briefly re-enables Fluent's
    // isolating marks while it reloads bundles before disabling them
    // again — calling it here would race with every other test in this
    // binary that resolves a message via the same shared static.
    assert_eq!(
        fl!(LANGUAGE_LOADER, "i18n-loader-smoke-test"),
        "Localization loaded."
    );
}

#[test]
fn a_missing_message_renders_a_marker_that_names_its_id() {
    assert_eq!(
        LANGUAGE_LOADER.get("i18n-no-such-message"),
        "No localization for id: \"i18n-no-such-message\""
    );
}

#[test]
fn arguments_interpolate_as_plain_text_and_select_plural_variants() {
    assert_eq!(
        fl!(
            LANGUAGE_LOADER,
            "hotkey-shortcut-leader",
            leader = "Ctrl+K",
            digit = 3
        ),
        "Ctrl+K then 3"
    );
    assert_eq!(
        fl!(LANGUAGE_LOADER, "diag-count-info", count = 1),
        "1 info item"
    );
    let count = String::from("2");
    assert_eq!(
        fl!(LANGUAGE_LOADER, "diag-count-info", count = count.as_str(),),
        "2 info items"
    );
}

#[test]
fn c_and_posix_locales_are_not_treated_as_language_tags() {
    for locale in ["C", "C.UTF-8", "C.utf8", "POSIX", "POSIX@variant"] {
        assert!(is_c_locale(locale), "{locale}");
    }
    for locale in ["en_US.UTF-8", "uk_UA.UTF-8", "ca"] {
        assert!(!is_c_locale(locale), "{locale}");
    }
}

#[test]
fn every_translation_has_the_same_messages_as_english() {
    let english_resource = include_str!("../../../i18n/en/scenedeck.ftl");
    let english = message_ids(english_resource);
    let english_variables = message_variables(english_resource);
    let bundles = embedded_bundles();
    let translations = bundles
        .iter()
        .filter(|(locale, _)| locale != "en")
        .map(|(locale, resource)| (locale.as_str(), resource.as_str()));

    for (locale, resource) in translations {
        let translated = message_ids(resource);
        let translated_variables = message_variables(resource);
        let missing = english.difference(&translated).copied().collect::<Vec<_>>();
        let unexpected = translated.difference(&english).copied().collect::<Vec<_>>();
        assert!(
            missing.is_empty() && unexpected.is_empty(),
            "locale {locale} is out of sync: missing={missing:?}, unexpected={unexpected:?}"
        );
        assert_eq!(
            translated_variables, english_variables,
            "locale {locale} uses a different set of Fluent variables"
        );
    }
}

/// The bundles each requested locale list loads today, in fallback order;
/// the first is the current language.
///
/// `init(Some(tag))` requests one tag and `None` requests the desktop list,
/// so these lists stand for both. A replacement loader must keep every row,
/// or users silently get another translation.
const NEGOTIATION: &[(&[&str], &[&str])] = &[
    (&["de-CH"], &["de-CH", "de", "en"]),
    (&["de-AT"], &["de", "de-CH", "en"]),
    (&["de"], &["de", "de-CH", "en"]),
    (&["pt-BR"], &["pt-PT", "en"]),
    (&["pt"], &["pt-PT", "en"]),
    (&["uk-UA"], &["uk", "en"]),
    (&["es-MX"], &["es", "en"]),
    (&["it-CH"], &["it", "en"]),
    (&["pl-PL"], &["pl", "en"]),
    (&["en-GB"], &["en"]),
    (&["en-US"], &["en"]),
    (&["fr"], &["en"]),
    (&["sr-Latn-RS"], &["en"]),
    (&["fr", "de"], &["de", "de-CH", "en"]),
    (&["de-CH", "es"], &["de-CH", "de", "es", "en"]),
    (&[], &["en"]),
];

#[test]
fn requested_locales_negotiate_to_the_bundles_they_load_today() {
    let mismatches: Vec<_> = NEGOTIATION
        .iter()
        .filter_map(|(requested, expected)| {
            // A fresh loader, so the shared LANGUAGE_LOADER other tests read
            // is never switched away from English.
            let loader = fluent_language_loader!();
            let requested_ids: Vec<LanguageIdentifier> = requested
                .iter()
                .map(|tag| tag.parse().expect("table tags are valid"))
                .collect();
            let loaded: Vec<String> = i18n_embed::select(&loader, &Localizations, &requested_ids)
                .unwrap_or_else(|error| panic!("{requested:?}: {error}"))
                .iter()
                .map(ToString::to_string)
                .collect();
            (loaded != *expected)
                .then(|| format!("{requested:?} loads {loaded:?}, pinned {expected:?}"))
        })
        .collect();
    assert!(mismatches.is_empty(), "{mismatches:#?}");
}

const DESKTOP_VARIABLES: [&str; 4] = ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"];

/// What `init(None)` loads for a desktop environment today, in fallback
/// order. Each row sets the [`DESKTOP_VARIABLES`] in order; an empty value
/// unsets the variable. The C and POSIX rows request untranslated messages
/// even when `LANGUAGE` names a locale.
const DESKTOP_NEGOTIATION: &[([&str; 4], &[&str])] = &[
    (["", "", "", ""], &["en"]),
    (["", "", "", "de_CH.UTF-8"], &["de-CH", "de", "en"]),
    (["", "", "", "pt_BR.UTF-8"], &["pt-PT", "en"]),
    (
        ["", "", "uk_UA.UTF-8", "de_DE.UTF-8"],
        &["uk", "de", "de-CH", "en"],
    ),
    (
        ["", "es_MX.UTF-8", "uk_UA.UTF-8", "de_DE.UTF-8"],
        &["es", "uk", "de", "de-CH", "en"],
    ),
    (
        ["fr_FR@euro:pl_PL::it", "", "", "de_DE"],
        &["pl", "it", "de", "de-CH", "en"],
    ),
    (
        ["de_DE:de_DE.UTF-8", "", "", "de_DE@euro"],
        &["de", "de-CH", "en"],
    ),
    (["de", "", "", "C.UTF-8"], &["en"]),
    (["", "POSIX", "", "de_DE.UTF-8"], &["en"]),
    (["", "", "", "C"], &["en"]),
    (["", "", "", "en_US.UTF-8"], &["en"]),
    (["", "", "", "sr_RS@latin"], &["en"]),
    (["", "", "", "not a locale"], &["en"]),
];

/// Runs in a child process, because it rewrites the locale environment and
/// switches the shared loader.
#[test]
fn desktop_locale_environment_negotiates_to_the_bundles_it_loads_today() {
    const CHILD: &str = "SCENEDECK_I18N_DESKTOP_TEST_CHILD";
    const NAME: &str =
        "infra::i18n::tests::desktop_locale_environment_negotiates_to_the_bundles_it_loads_today";
    if std::env::var_os(CHILD).is_none() {
        let output = std::process::Command::new(std::env::current_exe().expect("test binary"))
            .args(["--exact", NAME, "--nocapture", "--test-threads=1"])
            .env(CHILD, "1")
            .output()
            .expect("run the isolated desktop locale test");
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success() && stdout.contains("1 passed"),
            "{stdout}\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }

    let mismatches: Vec<_> = DESKTOP_NEGOTIATION
        .iter()
        .filter_map(|(environment, expected)| {
            for (name, value) in DESKTOP_VARIABLES.iter().zip(environment) {
                if value.is_empty() {
                    std::env::remove_var(name);
                } else {
                    std::env::set_var(name, value);
                }
            }
            init(None);
            let loaded: Vec<String> = LANGUAGE_LOADER
                .current_languages()
                .iter()
                .map(ToString::to_string)
                .collect();
            (loaded != *expected)
                .then(|| format!("{environment:?} loads {loaded:?}, pinned {expected:?}"))
        })
        .collect();
    assert!(mismatches.is_empty(), "{mismatches:#?}");
}

#[test]
fn every_embedded_bundle_loads_without_errors() {
    let bundles = embedded_bundles();
    assert!(
        bundles.iter().any(|(locale, _)| locale == "en"),
        "the en fallback bundle is not embedded"
    );
    for (locale, text) in &bundles {
        bundle_without_errors(locale, text);
    }
}

/// The IV gate: every embedded bundle parses and loads without an error, and
/// selecting its locale makes it the shared loader's current language and
/// renders that bundle's own smoke text. The current-language check catches
/// `de-CH` resolving to `de`, whose smoke text is the same; the text check
/// catches a locale that is selected but renders the English fallback.
#[test]
#[ignore = "mutates the shared global LANGUAGE_LOADER; run alone via \
            `cargo test -- --ignored --test-threads=1`, not part of the default suite"]
fn every_shipped_locale_parses_and_loads() {
    for (locale, text) in embedded_bundles() {
        let expected = smoke_text(&locale, &bundle_without_errors(&locale, &text));
        init(Some(&locale));
        assert_eq!(
            LANGUAGE_LOADER.current_language().to_string(),
            locale,
            "locale {locale} was not selected"
        );
        assert_eq!(
            fl!(LANGUAGE_LOADER, "i18n-loader-smoke-test"),
            expected,
            "locale {locale} did not render its own bundle"
        );
    }
}

use super::*;
use crate::fl;
use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::FluentResource;
use std::collections::{BTreeMap, BTreeSet};
use unic_langid::LanguageIdentifier;

const SMOKE_MESSAGE: &str = "i18n-loader-smoke-test";

/// `(locale, .ftl text)` for every bundle embedded in the binary, read from
/// the same table the loader reads. `every_catalog_directory_is_embedded`
/// keeps that table equal to the `i18n/` directories.
fn embedded_bundles() -> Vec<(String, String)> {
    let mut bundles: Vec<_> = shipped_catalogs()
        .map(|(locale, text)| (locale.to_string(), text.to_string()))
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
    // The loader strips CRLF before parsing; do the same so this sees what it sees.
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
    // Deliberately does not call `init()`: LANGUAGE_LOADER starts on the
    // `en` fallback, and switching it here would change the text every
    // other test in this binary reads from the same shared static.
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
        assert!(negotiate::is_c_locale(locale), "{locale}");
    }
    for locale in ["en_US.UTF-8", "uk_UA.UTF-8", "ca"] {
        assert!(!negotiate::is_c_locale(locale), "{locale}");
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

/// Messages whose English text is also right in every translation: key
/// names and units.
const KEPT_IN_ENGLISH: &[&str] = &[
    "hotkey-modifier-ctrl-alt",
    "hotkey-modifier-ctrl-shift",
    "status-bar-bitrate",
];

/// `(locale, message id)` translations still missing. The list only shrinks:
/// an entry whose message is translated fails the test until it is removed.
const NOT_YET_TRANSLATED: &[(&str, &str)] = &[];

/// The literal text of every message, keyed by id: value, attributes and
/// select variants, with each placeable replaced by a space and whitespace
/// collapsed. Variable names are not prose, so they never count as English.
fn message_prose(locale: &str, resource: &str) -> BTreeMap<String, String> {
    let resource = fluent_syntax::parser::parse(resource)
        .unwrap_or_else(|(_, errors)| panic!("locale {locale} does not parse: {errors:?}"));
    resource
        .body
        .iter()
        .filter_map(|entry| match entry {
            fluent_syntax::ast::Entry::Message(message) => Some(message),
            _ => None,
        })
        .map(|message| {
            let mut text = String::new();
            let patterns = message
                .value
                .iter()
                .chain(message.attributes.iter().map(|attribute| &attribute.value));
            for pattern in patterns {
                push_pattern_text(pattern, &mut text);
            }
            let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
            (message.id.name.to_string(), collapsed)
        })
        .collect()
}

fn push_pattern_text(pattern: &fluent_syntax::ast::Pattern<&str>, text: &mut String) {
    use fluent_syntax::ast::{Expression, PatternElement};
    for element in &pattern.elements {
        match element {
            PatternElement::TextElement { value } => text.push_str(value),
            PatternElement::Placeable {
                expression: Expression::Select { variants, .. },
            } => {
                for variant in variants {
                    text.push(' ');
                    push_pattern_text(&variant.value, text);
                }
            }
            PatternElement::Placeable { .. } => text.push(' '),
        }
    }
}

/// Two words of three or more letters make a phrase a translator should
/// have seen; a lone loanword ("Mixer", "Replay") or a unit does not.
fn reads_as_a_phrase(prose: &str) -> bool {
    prose
        .split(|character: char| !character.is_alphabetic())
        .filter(|word| word.chars().count() >= 3)
        .nth(1)
        .is_some()
}

/// A translation that repeats an English phrase byte for byte was copied,
/// not translated: `every_translation_has_the_same_messages_as_english`
/// passes it because only ids and variables are compared.
#[test]
fn no_translation_repeats_english_prose() {
    let bundles = embedded_bundles();
    let english = bundles
        .iter()
        .find(|(locale, _)| locale == "en")
        .map(|(locale, resource)| message_prose(locale, resource))
        .expect("the en fallback bundle is embedded");
    let mut copied = BTreeSet::new();
    for (locale, resource) in bundles.iter().filter(|(locale, _)| locale != "en") {
        for (id, prose) in message_prose(locale, resource) {
            if english.get(&id) == Some(&prose) && reads_as_a_phrase(&prose) {
                copied.insert((locale.clone(), id));
            }
        }
    }

    let allowed = |(locale, id): &(String, String)| {
        KEPT_IN_ENGLISH.contains(&id.as_str())
            || NOT_YET_TRANSLATED.contains(&(locale.as_str(), id.as_str()))
    };
    let untranslated: Vec<_> = copied.iter().filter(|entry| !allowed(entry)).collect();
    assert!(
        untranslated.is_empty(),
        "these translations repeat the English text; translate them: {untranslated:#?}"
    );
    let stale: Vec<_> = KEPT_IN_ENGLISH
        .iter()
        .filter(|kept| !copied.iter().any(|(_, id)| id == *kept))
        .map(|id| ("*", *id))
        .chain(
            NOT_YET_TRANSLATED
                .iter()
                .filter(|(locale, id)| !copied.contains(&(locale.to_string(), id.to_string())))
                .copied(),
        )
        .collect();
    assert!(
        stale.is_empty(),
        "these allow-list entries no longer match English text; remove them: {stale:#?}"
    );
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
            let loader = Loader::new();
            let requested_ids: Vec<LanguageIdentifier> = requested
                .iter()
                .map(|tag| tag.parse().expect("table tags are valid"))
                .collect();
            loader.select(&requested_ids);
            let loaded: Vec<String> = loader
                .current_languages()
                .iter()
                .map(ToString::to_string)
                .collect();
            (loaded != *expected)
                .then(|| format!("{requested:?} loads {loaded:?}, pinned {expected:?}"))
        })
        .collect();
    assert!(mismatches.is_empty(), "{mismatches:#?}");
}

#[test]
fn select_drops_cached_argument_free_messages() {
    let loader = Loader::new();
    let english = loader.get(SMOKE_MESSAGE);
    let german: LanguageIdentifier = "de".parse().expect("tag");
    loader.select(&[german]);
    let translated = loader.get(SMOKE_MESSAGE);
    assert_ne!(translated, english);
    assert_eq!(loader.get(SMOKE_MESSAGE), translated);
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
    let isolated = crate::infra::isolated_test!();
    if !isolated.is_child() {
        isolated.run_child();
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

/// A locale tag the config cannot have produced still gets a translation:
/// it requests the desktop locales directly, which skips the C-locale check
/// `None` makes.
#[test]
fn an_unparsable_locale_tag_requests_the_desktop_locales() {
    let environment = [("LANGUAGE", "de_DE:uk"), ("LANG", "C.UTF-8")];
    let variable = |name: &str| {
        environment
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value.to_string())
    };
    let requested = |tag| -> Vec<String> {
        negotiate::requested_locales(tag, variable)
            .iter()
            .map(ToString::to_string)
            .collect()
    };

    assert_eq!(requested(Some("not a tag")), ["de-DE", "uk"]);
    assert_eq!(requested(None), Vec::<String>::new());
    assert_eq!(requested(Some("pt-PT")), ["pt-PT"]);
}

#[test]
fn a_non_unicode_locale_variable_is_warned_and_skipped() {
    use std::os::unix::ffi::OsStringExt;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use tracing_subscriber::layer::{Context, SubscriberExt};

    struct SawLang(Arc<AtomicBool>);

    impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for SawLang {
        fn on_event(&self, event: &tracing::Event<'_>, _: Context<'_, S>) {
            event.record(&mut LangVisit(&self.0));
        }
    }

    struct LangVisit<'a>(&'a AtomicBool);

    impl tracing::field::Visit for LangVisit<'_> {
        fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
            if field.name() == "variable" && value == "LANG" {
                self.0.store(true, Ordering::Relaxed);
            }
        }

        fn record_debug(&mut self, _field: &tracing::field::Field, _value: &dyn std::fmt::Debug) {}
    }

    let saw = Arc::new(AtomicBool::new(false));
    let subscriber = tracing_subscriber::registry().with(SawLang(Arc::clone(&saw)));
    let skipped = tracing::subscriber::with_default(subscriber, || {
        super::locale_value(
            "LANG",
            Err(std::env::VarError::NotUnicode(
                std::ffi::OsString::from_vec(vec![0xFF]),
            )),
        )
    });
    assert!(skipped.is_none());
    assert!(saw.load(Ordering::Relaxed));
    assert!(super::locale_value("LANG", Err(std::env::VarError::NotPresent)).is_none());
    assert_eq!(
        super::locale_value("LC_ALL", Ok("de".into())).as_deref(),
        Some("de")
    );
}

#[test]
fn every_catalog_directory_is_embedded() {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("i18n");
    let on_disk: BTreeSet<String> = std::fs::read_dir(&directory)
        .unwrap_or_else(|error| panic!("read {}: {error}", directory.display()))
        .map(|entry| entry.expect("i18n directory entry"))
        .filter(|entry| entry.path().join("scenedeck.ftl").is_file())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    let embedded: BTreeSet<String> = shipped_catalogs()
        .map(|(locale, _)| locale.to_string())
        .collect();

    assert_eq!(embedded, on_disk);
    assert_eq!(
        shipped_catalogs().next().map(|(locale, _)| locale),
        Some("en")
    );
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

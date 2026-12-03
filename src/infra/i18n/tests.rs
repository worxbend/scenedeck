use super::*;
use crate::domain::appearance::language::Language;
use i18n_embed_fl::fl;
use std::collections::{BTreeMap, BTreeSet};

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
    let translations = [
        ("de-CH", include_str!("../../../i18n/de-CH/scenedeck.ftl")),
        ("de", include_str!("../../../i18n/de/scenedeck.ftl")),
        ("es", include_str!("../../../i18n/es/scenedeck.ftl")),
        ("it", include_str!("../../../i18n/it/scenedeck.ftl")),
        ("pl", include_str!("../../../i18n/pl/scenedeck.ftl")),
        ("pt-PT", include_str!("../../../i18n/pt-PT/scenedeck.ftl")),
        ("uk", include_str!("../../../i18n/uk/scenedeck.ftl")),
    ];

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

#[test]
#[ignore = "mutates the shared global LANGUAGE_LOADER; run alone via \
            `cargo test -- --ignored --test-threads=1`, not part of the default suite"]
fn every_shipped_locale_parses_and_loads() {
    for language in Language::ALL {
        let Some(tag) = language.locale_tag() else {
            continue;
        };
        init(Some(tag));
        let resolved = fl!(LANGUAGE_LOADER, "i18n-loader-smoke-test");
        assert_ne!(
            resolved, "i18n-loader-smoke-test",
            "locale {tag} failed to load (fl! fell back to the raw message id)"
        );
        assert!(
            !resolved.is_empty(),
            "locale {tag} resolved to an empty string"
        );
    }
}

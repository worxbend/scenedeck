//! English titles, headings and button labels use sentence case.
//!
//! Only the first word and names start with a capital letter: "Scene
//! hotkeys", not "Scene Hotkeys". Other locales follow their own grammar
//! (German capitalizes every noun), so only the `en` catalog is checked.
//! The rule itself is written down in docs/developer-guide.md.

/// Id endings of the messages that title a page, group, row or dialog, or
/// label a button.
const TITLE_SUFFIXES: &[&str] = &["-title", "-heading", "-label", "-button"];

/// Capitalized words that are names: the SceneDeck pages. Acronyms and
/// brands such as OBS, CSS or SceneDeck need no entry, because they carry a
/// second capital.
const NAMES: &[&str] = &[
    "Live",
    "Inventory",
    "Doctor",
    "Mixer",
    "Graph",
    "Stats",
    "Settings",
    "Help",
    "Sources",
];

/// The literal text of each `en` message value, keyed by id, with every
/// placeable replaced by a space.
fn english_values() -> Vec<(String, String)> {
    use fluent_syntax::ast::{Entry, PatternElement};
    let english = include_str!("../../../i18n/en/scenedeck.ftl");
    let resource = fluent_syntax::parser::parse(english)
        .unwrap_or_else(|(_, errors)| panic!("the en catalog does not parse: {errors:?}"));
    resource
        .body
        .iter()
        .filter_map(|entry| match entry {
            Entry::Message(message) => Some(message),
            _ => None,
        })
        .filter_map(|message| {
            let pattern = message.value.as_ref()?;
            let text = pattern
                .elements
                .iter()
                .map(|element| match element {
                    PatternElement::TextElement { value } => *value,
                    PatternElement::Placeable { .. } => " ",
                })
                .collect::<String>();
            Some((message.id.name.to_string(), text))
        })
        .collect()
}

/// Words after the first that start with a capital but are neither a name
/// nor the start of a new sentence.
fn title_case_words(text: &str) -> Vec<String> {
    let mut starts_sentence = true;
    let mut flagged = Vec::new();
    for token in text.split_whitespace() {
        let word = token.trim_matches(|character: char| !character.is_alphanumeric());
        let mut characters = word.chars();
        let capitalized = characters.next().is_some_and(char::is_uppercase);
        let is_name = characters.any(char::is_uppercase) || NAMES.contains(&word);
        if capitalized && !starts_sentence && !is_name {
            flagged.push(word.to_string());
        }
        if !word.is_empty() {
            starts_sentence = token.ends_with(['.', '?', '!', ':']);
        }
    }
    flagged
}

#[test]
fn english_titles_and_button_labels_use_sentence_case() {
    let violations: Vec<_> = english_values()
        .into_iter()
        .filter(|(id, _)| TITLE_SUFFIXES.iter().any(|suffix| id.ends_with(suffix)))
        .filter_map(|(id, text)| {
            let words = title_case_words(&text);
            (!words.is_empty()).then(|| format!("{id} = {text} ({words:?})"))
        })
        .collect();
    assert!(
        violations.is_empty(),
        "capitalize only the first word and names in these English titles: {violations:#?}"
    );
}

#[test]
fn a_title_case_word_after_the_first_is_flagged() {
    assert_eq!(title_case_words("Scene Hotkeys"), ["Hotkeys"]);
    assert_eq!(
        title_case_words("Close Anyway (Changes May Be Lost)"),
        ["Anyway", "Changes", "May", "Be", "Lost"]
    );
}

#[test]
fn names_acronyms_and_new_sentences_are_not_flagged() {
    assert!(title_case_words("Open Inventory").is_empty());
    assert!(title_case_words("OBS connection for SceneDeck").is_empty());
    assert!(title_case_words("Stream: Inactive. Retry now?").is_empty());
}

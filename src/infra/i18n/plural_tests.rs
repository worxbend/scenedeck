//! Count messages pick the plural form each locale needs.
//!
//! Fluent selects a plural category only for a numeric argument: a count
//! passed as a string always falls to the default variant. Polish and
//! Ukrainian use the `one`, `few` and `many` categories where English uses
//! only `one`, and Ukrainian `one` also covers 21, 31 and so on. Every case
//! renders in a fresh loader, so the shared `LANGUAGE_LOADER` other tests
//! read never leaves English.

use std::collections::HashMap;

use fluent_bundle::FluentValue;

use super::Loader;

fn render<'args>(locale: &str, id: &str, args: HashMap<&'args str, FluentValue<'args>>) -> String {
    let loader = Loader::new();
    let language = locale.parse().expect("test locales are language tags");
    loader.select(&[language]);
    loader.get_args(id, args)
}

/// `id` in `locale` with every argument a number.
fn with_counts(locale: &str, id: &str, counts: &[(&str, usize)]) -> String {
    let args = counts
        .iter()
        .map(|&(name, count)| (name, FluentValue::from(count)))
        .collect();
    render(locale, id, args)
}

fn bookmarks_saved(locale: &str, count: usize) -> String {
    with_counts(locale, "bookmark-saved", &[("count", count)])
}

fn warnings_omitted(locale: &str, count: usize) -> String {
    with_counts(locale, "workspace-warning-omitted", &[("count", count)])
}

fn usage_partial(locale: &str, scenes: usize, items: usize) -> String {
    let counts = [("scenes", scenes), ("items", items)];
    with_counts(locale, "workspace-warning-usage-partial", &counts)
}

fn observed(locale: &str, seconds: usize) -> String {
    with_counts(locale, "control-observed", &[("seconds", seconds)])
}

fn dropped(locale: &str, count: usize) -> String {
    with_counts(locale, "status-bar-dropped", &[("count", count)])
}

fn hotkey_preview(locale: &str, slots: usize) -> String {
    let args = HashMap::from([
        ("first", FluentValue::from("Ctrl+1")),
        ("last", FluentValue::from("Ctrl+0")),
        ("count", FluentValue::from(slots)),
    ]);
    render(locale, "settings-hotkeys-preview-subtitle", args)
}

#[test]
fn polish_bookmark_counts_use_the_one_few_and_many_forms() {
    assert_eq!(
        [1, 2, 5, 12, 22].map(|count| bookmarks_saved("pl", count)),
        [
            "1 zakładka zapisana lokalnie",
            "2 zakładki zapisane lokalnie",
            "5 zakładek zapisanych lokalnie",
            "12 zakładek zapisanych lokalnie",
            "22 zakładki zapisane lokalnie",
        ]
    );
}

#[test]
fn ukrainian_bookmark_counts_use_the_one_few_and_many_forms() {
    assert_eq!(
        [1, 2, 5, 21, 22].map(|count| bookmarks_saved("uk", count)),
        [
            "Локально збережено 1 закладку",
            "Локально збережено 2 закладки",
            "Локально збережено 5 закладок",
            "Локально збережено 21 закладку",
            "Локально збережено 22 закладки",
        ]
    );
}

#[test]
fn polish_and_ukrainian_omitted_warning_counts_use_the_one_few_and_many_forms() {
    assert_eq!(
        [1, 2, 5, 22].map(|count| warnings_omitted("pl", count)),
        [
            "Pominięto 1 dodatkowe ostrzeżenie o źródłach",
            "Pominięto 2 dodatkowe ostrzeżenia o źródłach",
            "Pominięto 5 dodatkowych ostrzeżeń o źródłach",
            "Pominięto 22 dodatkowe ostrzeżenia o źródłach",
        ]
    );
    assert_eq!(
        [1, 2, 5, 21].map(|count| warnings_omitted("uk", count)),
        [
            "Пропущено ще 1 попередження про джерела",
            "Пропущено ще 2 попередження про джерела",
            "Пропущено ще 5 попереджень про джерела",
            "Пропущено ще 21 попередження про джерела",
        ]
    );
}

#[test]
fn partial_usage_search_names_each_limit_in_its_own_form() {
    assert_eq!(
        [
            usage_partial("en", 1, 1),
            usage_partial("en", 64, 900),
            usage_partial("de", 1, 1),
            usage_partial("pl", 1, 1),
            usage_partial("pl", 22, 5),
            usage_partial("uk", 21, 1),
            usage_partial("uk", 2, 5),
        ],
        [
            "Usage search is partial: limited to 1 scene and 1 inspected item",
            "Usage search is partial: limited to 64 scenes and 900 inspected items",
            "Verwendungssuche unvollständig: begrenzt auf 1 Szene und 1 geprüftes Element",
            "Wyszukiwanie użyć niepełne: ograniczone do 1 sceny i 1 sprawdzonego elementu",
            "Wyszukiwanie użyć niepełne: ograniczone do 22 scen i 5 sprawdzonych elementów",
            "Пошук використань неповний: обмежено 21 сценою та 1 перевіреним елементом",
            "Пошук використань неповний: обмежено 2 сценами та 5 перевіреними елементами",
        ]
    );
}

#[test]
fn two_form_locales_use_the_singular_for_one() {
    assert_eq!(
        [
            bookmarks_saved("en", 1),
            bookmarks_saved("en", 2),
            bookmarks_saved("es", 1),
            bookmarks_saved("it", 1),
            bookmarks_saved("pt-PT", 1),
            dropped("es", 1),
            dropped("it", 1),
            dropped("pt-PT", 1),
            dropped("pt-PT", 0),
        ],
        [
            "1 bookmark saved locally",
            "2 bookmarks saved locally",
            "1 marcador guardado localmente",
            "1 segnalibro salvato localmente",
            "1 marcador guardado localmente",
            "1 descartado",
            "1 perso",
            "1 perdida",
            "0 perdidas",
        ]
    );
}

#[test]
fn the_observation_age_says_second_for_one() {
    assert_eq!(
        [
            observed("en", 1),
            observed("en", 0),
            observed("de", 1),
            observed("es", 1),
        ],
        [
            "Last observation: 1 second ago. Refresh before relying on this state.",
            "Last observation: 0 seconds ago. Refresh before relying on this state.",
            "Letzte Erfassung: vor 1 Sekunde. Aktualisieren Sie, bevor Sie sich auf diesen \
             Zustand verlassen.",
            "Última observación: hace 1 segundo. Actualiza antes de confiar en este estado.",
        ]
    );
}

#[test]
fn the_hotkey_preview_names_its_slot_count_in_the_right_form() {
    assert_eq!(
        [
            hotkey_preview("en", 1),
            hotkey_preview("en", 10),
            hotkey_preview("pl", 2),
            hotkey_preview("pl", 10),
            hotkey_preview("uk", 1),
            hotkey_preview("uk", 3),
            hotkey_preview("uk", 10),
        ],
        [
            "Ctrl+1 switches the first scene on Live.",
            "Ctrl+1 … Ctrl+0 switch the first 10 scenes on Live.",
            "Ctrl+1 … Ctrl+0 przełączają pierwsze 2 sceny na stronie Na żywo.",
            "Ctrl+1 … Ctrl+0 przełączają pierwsze 10 scen na stronie Na żywo.",
            "Ctrl+1 перемикає першу сцену на сторінці «Наживо».",
            "Ctrl+1 … Ctrl+0 перемикають перші 3 сцени на сторінці «Наживо».",
            "Ctrl+1 … Ctrl+0 перемикають перші 10 сцен на сторінці «Наживо».",
        ]
    );
}

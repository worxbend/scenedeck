use super::*;

fn offenders(source: &str, english: &str, translations: &[(&str, &str)]) -> Vec<String> {
    let catalogs = Catalogs::parse(
        std::iter::once((SOURCE_LOCALE, english)).chain(translations.iter().copied()),
    )
    .expect("fixture catalogs parse");
    file_offenders("fixture.rs", source, &catalogs).1
}

#[test]
fn a_repeated_message_id_names_both_definition_lines() {
    let source = "greeting = Hello { $user }\n\ngreeting = Hallo\n";
    let Err(errors) = catalog(source) else {
        panic!("duplicate id parsed");
    };
    let error = errors.join("\n");
    assert!(error.contains("greeting"), "{error}");
    assert!(error.contains("1:"), "{error}");
    assert!(error.contains("3"), "{error}");
}

#[test]
fn a_call_that_matches_every_locale_passes() {
    let source = r#"fn f() { fl!(LANGUAGE_LOADER, "greeting", user = name,); }"#;
    let problems = offenders(
        source,
        "greeting = Hello { $user }",
        &[("de", "greeting = Hallo { $user }")],
    );
    assert!(problems.is_empty(), "{problems:?}");
}

#[test]
fn a_renamed_english_variable_is_reported() {
    let source = r#"fn f() { fl!(LANGUAGE_LOADER, "greeting", user = name); }"#;
    let problems = offenders(source, "greeting = Hello { $person }", &[]);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].contains("fixture.rs:1: en"), "{problems:?}");
}

#[test]
fn a_call_without_arguments_to_a_message_with_variables_is_reported() {
    let source = r#"fn f() { fl!(LANGUAGE_LOADER, "greeting"); }"#;
    let problems = offenders(source, "greeting = Hello { $user }", &[]);
    assert_eq!(problems.len(), 1, "{problems:?}");
}

#[test]
fn an_unknown_message_id_is_reported() {
    let source = r#"fn f() { fl!(LANGUAGE_LOADER, "farewell"); }"#;
    let problems = offenders(source, "greeting = Hello", &[]);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(
        problems[0].contains("not in the en catalog"),
        "{problems:?}"
    );
}

#[test]
fn a_translation_that_reads_other_variables_is_reported() {
    let source = r#"fn f() { fl!(LANGUAGE_LOADER, "greeting", user = name); }"#;
    let problems = offenders(
        source,
        "greeting = Hello { $user }",
        &[("de", "greeting = Hallo { $name }"), ("es", "other = Hola")],
    );
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].contains(": de message"), "{problems:?}");
}

#[test]
fn calls_inside_other_macros_and_call_arguments_are_checked() {
    let source = r#"fn f() {
        assert_eq!(
            format!("{}", fl!(LANGUAGE_LOADER, "outer", inner = fl!(LANGUAGE_LOADER, "inner"))),
            "",
        );
    }"#;
    let catalogs = Catalogs::parse([(SOURCE_LOCALE, "outer = { $inner }\ninner = x")])
        .expect("fixture catalogs parse");
    let (calls, problems) = file_offenders("fixture.rs", source, &catalogs);
    assert_eq!((calls, problems.len()), (2, 0), "{problems:?}");
}

#[test]
fn variables_are_read_through_selectors_functions_and_message_references() {
    let english = "\
base = { $name }
count = { $n ->
    [one] one { $item }
   *[other] { NUMBER($total) } { base } { base-titled.title }
}
base-titled = x
    .title = { $title }
";
    let catalogs = Catalogs::parse([(SOURCE_LOCALE, english)]).expect("fixture catalogs parse");
    let expected: BTreeSet<_> = ["item", "n", "name", "title", "total"]
        .into_iter()
        .map(String::from)
        .collect();
    assert_eq!(catalogs.english.variables["count"], expected);
}

#[test]
fn a_call_of_another_shape_is_reported_instead_of_skipped() {
    for source in [
        r#"fn f() { fl!(LANGUAGE_LOADER); }"#,
        r#"fn f() { fl!(LANGUAGE_LOADER, "greeting", user = a, user = b); }"#,
        r#"fn f() { fl!(LANGUAGE_LOADER, "greeting", "title"); }"#,
    ] {
        let problems = offenders(source, "greeting = Hello { $user }", &[]);
        assert_eq!(problems.len(), 1, "{source}: {problems:?}");
        assert!(problems[0].contains("fl! call is not"), "{problems:?}");
    }
}

fn unused(source: &str, english: &str) -> Vec<String> {
    let catalogs = Catalogs::parse([(SOURCE_LOCALE, english)]).expect("fixture catalogs parse");
    let call_ids = fl_calls(source)
        .expect("fixture calls parse")
        .into_iter()
        .map(|call| call.id)
        .collect();
    unreferenced_messages(&catalogs.english, &call_ids)
        .into_iter()
        .map(String::from)
        .collect()
}

#[test]
fn a_message_no_call_names_is_reported() {
    let source = r#"fn f() { fl!(LANGUAGE_LOADER, "greeting"); }"#;
    assert_eq!(
        unused(source, "greeting = Hello\nfarewell = Bye\n"),
        ["farewell"]
    );
}

#[test]
fn a_message_reached_through_another_message_is_kept() {
    let source = r#"fn f() { fl!(LANGUAGE_LOADER, "outer"); }"#;
    let english = "outer = { middle }\nmiddle = { inner.title }\ninner = x\n    .title = y\n";
    assert!(unused(source, english).is_empty());
}

#[test]
fn a_message_reached_only_from_an_unused_message_is_reported() {
    let source = r#"fn f() { fl!(LANGUAGE_LOADER, "greeting"); }"#;
    let english = "greeting = Hello\nstale = { fragment }\nfragment = x\n";
    assert_eq!(unused(source, english), ["fragment", "stale"]);
}

#[test]
fn a_reference_cycle_no_call_names_is_reported() {
    let source = r#"fn f() { fl!(LANGUAGE_LOADER, "greeting"); }"#;
    let english = "greeting = Hello\nping = { pong }\npong = { ping }\n";
    assert_eq!(unused(source, english), ["ping", "pong"]);
}

#[test]
fn a_message_that_only_references_itself_is_reported() {
    let source = r#"fn f() { fl!(LANGUAGE_LOADER, "greeting"); }"#;
    assert_eq!(
        unused(source, "greeting = Hello\nloop = { loop }\n"),
        ["loop"]
    );
}

#[test]
fn a_catalog_syntax_error_is_reported_with_its_line() {
    let errors = Catalogs::parse([(SOURCE_LOCALE, "ok = fine\nbroken = { ! }\nnext = x\n")])
        .err()
        .expect("a broken catalog is refused");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].starts_with("  en/scenedeck.ftl:2:"), "{errors:?}");
}

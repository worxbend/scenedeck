//! Where tests live and how far one suite may reach into another.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::architecture_tests::scanner::{
    count_ratchet, source_files, src_root, test_layout, test_source_files, TestLayout,
};

/// Files that declare a tests module with more than private visibility,
/// and how many. Each fixture they share moves to its layer's
/// `test_support` module; then the module goes private and the row goes.
const PUBLIC_TESTS_MODULES: &[(&str, usize)] =
    &[("ui/action_catalog.rs", 1), ("ui/preflight.rs", 1)];

/// Lines per file that reach into another module's tests module for a
/// fixture: today `ui::action_catalog::tests`, `ui::preflight::tests` and
/// `controller::state::tests::fixtures`.
const BORROWED_FIXTURES: &[(&str, usize)] = &[
    ("controller/state/mixer/tests.rs", 1),
    ("ui/action_shortcuts/tests.rs", 4),
    ("ui/audio_presets/tests.rs", 1),
    ("ui/bookmarks.rs", 1),
    ("ui/command_palette.rs", 2),
    ("ui/global_shortcuts.rs", 1),
    ("ui/global_shortcuts/portal/tests.rs", 1),
    ("ui/health_alerts.rs", 1),
    ("ui/health_alerts/audio_editor/tests.rs", 1),
    ("ui/operator_picker.rs", 2),
    ("ui/pages/live/tests.rs", 1),
    ("ui/preflight/tests.rs", 1),
    ("ui/quick_actions.rs", 3),
    ("ui/report_history/tests.rs", 1),
    ("ui/session_reports.rs", 1),
    ("ui/window/tests/assembled_window.rs", 1),
    ("ui/workspace.rs", 1),
];

/// The one file that starts the test binary again, and the one line it
/// does so on. Its exact count also proves the scanner still finds it.
const TEST_BINARY_RE_EXECS: &[(&str, usize)] = &[("infra/test_support/isolated.rs", 1)];

/// Every module file, production and test-only.
fn every_source_file() -> Vec<PathBuf> {
    let mut files = source_files();
    files.extend(test_source_files());
    files
}

/// Count, per file, the lines that `rule` picks out of its test layout.
fn layout_ratchet(
    ceilings: &[(&str, usize)],
    counted: &str,
    rule: fn(&TestLayout) -> &BTreeSet<usize>,
) -> Vec<String> {
    count_ratchet(&every_source_file(), ceilings, counted, |path, source| {
        rule(&test_layout(path, source)).len()
    })
}

/// A `tests` module stays private to the module it tests.
///
/// A suite that exports its helpers becomes a fixture library other suites
/// import, so changing one test breaks unrelated ones. A fixture two
/// modules need goes in the layer's tests-only `test_support` module.
#[test]
fn tests_modules_stay_private() {
    let offenders = layout_ratchet(
        PUBLIC_TESTS_MODULES,
        "non-private tests modules",
        |layout| &layout.public_tests_modules,
    );

    assert!(
        offenders.is_empty(),
        "Declare `mod tests;` without a visibility and move shared fixtures \
         to the layer's `test_support` module; lower a ceiling to the count \
         it reports (0 when it says remove it):\n{}",
        offenders.join("\n")
    );
}

/// Tests take fixtures from `test_support`, not from another suite.
///
/// Only a tests module itself and the module that declares it may name it.
/// A path through an imported module name, such as
/// `action_catalog::tests::connected`, always names another suite.
#[test]
fn tests_do_not_borrow_another_suites_fixtures() {
    let offenders = layout_ratchet(
        BORROWED_FIXTURES,
        "lines naming another module's tests",
        |layout| &layout.borrowed_fixtures,
    );

    assert!(
        offenders.is_empty(),
        "Import the fixture from the layer's `test_support` module instead \
         of another module's `tests`; lower a ceiling to the count it \
         reports (0 when it says remove it):\n{}",
        offenders.join("\n")
    );
}

/// Modules live at the path their name gives them.
///
/// A `#[path]` mount hides a test file beside its module instead of inside
/// the module's directory, and the file's module path no longer says where
/// it is, which breaks every check that resolves `super::` from it.
#[test]
fn no_module_is_mounted_with_a_path_attribute() {
    let offenders = layout_ratchet(&[], "`#[path]` mounts", |layout| &layout.path_mounts);

    assert!(
        offenders.is_empty(),
        "Move the file to the path its module name gives it instead of \
         mounting it with `#[path]`:\n{}",
        offenders.join("\n")
    );
}

/// Tests that need their own process go through `isolated_test!`.
///
/// A child started by hand with a literal `--exact` path passes without
/// running once the test moves, because libtest exits 0 with `0 passed`.
/// The shared runner derives the path and demands exactly one pass.
#[test]
fn only_the_isolated_runner_re_executes_the_test_binary() {
    let offenders = layout_ratchet(
        TEST_BINARY_RE_EXECS,
        "lines naming `current_exe`",
        |layout| &layout.test_binary_re_execs,
    );

    assert!(
        offenders.is_empty(),
        "Run the test in its own process with `crate::infra::isolated_test!` \
         instead of starting the test binary yourself:\n{}",
        offenders.join("\n")
    );
}

/// The test-layout checks read every file only tests compile: out-of-line
/// test modules, every module those declare, and files that are test-only
/// by their own attributes. A walk that missed them would pass vacuously.
#[test]
fn test_sources_are_every_file_only_tests_compile() {
    let tests = test_source_files();
    let production = source_files();
    for file in [
        "architecture_tests/mod.rs",
        "architecture_tests/scanner_tests.rs",
        "controller/refresh_controller/event_loop_tests.rs",
        "controller/state/tests/fixtures.rs",
        "ui/window/tests/assembled_window.rs",
    ] {
        let file = PathBuf::from(file);
        assert!(tests.contains(&file), "{} is a test source", file.display());
        assert!(
            !production.contains(&file),
            "{} is not production",
            file.display()
        );
    }
    assert!(
        tests.iter().all(|file| !production.contains(file)),
        "a file is either production or test-only"
    );
    let unreached: Vec<_> = rust_files_under(&src_root())
        .into_iter()
        .filter(|file| !tests.contains(file) && !production.contains(file))
        .collect();
    assert!(
        unreached.is_empty(),
        "no `mod` declaration reaches these files, so no check reads them; \
         declare them or delete them: {unreached:?}"
    );
}

/// Every `.rs` file under `directory`, relative to `src/`.
fn rust_files_under(directory: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(directory)
        .unwrap_or_else(|error| panic!("cannot list {}: {error}", directory.display()));
    entries
        .map(|entry| entry.expect("directory entry is readable").path())
        .flat_map(|path| {
            if path.is_dir() {
                rust_files_under(&path)
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                vec![path
                    .strip_prefix(src_root())
                    .expect("file stays under src/")
                    .to_path_buf()]
            } else {
                Vec::new()
            }
        })
        .collect()
}

fn layout_of(file: &str, source: &str) -> TestLayout {
    test_layout(Path::new(file), source)
}

#[test]
fn only_private_tests_modules_pass() {
    for source in [
        "pub mod tests;",
        "#[cfg(test)]\npub(crate) mod tests {}",
        "#[cfg(test)]\npub(super) mod control_tests;",
        "#[cfg(test)]\npub(in crate::ui) mod tests;",
    ] {
        let found = layout_of("ui/page.rs", source).public_tests_modules;
        assert_eq!(found.len(), 1, "{source}");
    }
    for source in [
        "#[cfg(test)]\nmod tests;",
        "#[cfg(test)]\nmod tests { pub(super) fn fixture() {} }",
        "#[cfg(test)]\npub(crate) mod test_support;",
        "pub(crate) mod contests;",
    ] {
        let found = layout_of("ui/page.rs", source).public_tests_modules;
        assert!(found.is_empty(), "{source}");
    }
}

/// An unlisted file that declares a public tests module fails the ratchet:
/// without its row, every listed file is reported. Read from the table, so
/// paying a row down never breaks this test.
#[test]
fn a_public_tests_module_without_a_row_fails() {
    let unlisted = layout_ratchet(&[], "tests modules", |layout| &layout.public_tests_modules);
    for (file, count) in PUBLIC_TESTS_MODULES {
        let expected = format!("{file}: {count} tests modules, no ceiling");
        assert!(
            unlisted.iter().any(|hit| hit.contains(&expected)),
            "{expected} missing from {unlisted:?}"
        );
    }
}

#[test]
fn every_way_of_naming_current_exe_is_a_re_exec() {
    let source = "#[cfg(test)]\nmod tests {\n\
                  use std::env::current_exe;\n\
                  fn a() { std::env::current_exe(); }\n\
                  fn b() { assert!(env::current_exe().is_ok()); }\n\
                  fn c() { let _ = \"current_exe()\"; }\n\
                  fn d() { info!(target: \"test\", std::env::current_exe()); }\n}";
    assert_eq!(
        layout_of("ui/page.rs", source).test_binary_re_execs,
        BTreeSet::from([3, 4, 5, 7])
    );
}

#[test]
fn path_mounts_are_found_on_inline_and_out_of_line_modules() {
    let source = "#[cfg(test)]\n#[path = \"page_tests.rs\"]\nmod tests;\n\
                  #[path = \"rows\"]\nmod rows { mod list; }\nmod plain;";
    assert_eq!(
        layout_of("ui/page.rs", source).path_mounts,
        BTreeSet::from([3, 5])
    );
}

#[test]
fn naming_another_modules_tests_is_borrowing() {
    for (file, source) in [
        ("ui/workspace.rs", "#[cfg(test)]\nmod tests { use crate::ui::action_catalog::tests::connected; }"),
        ("ui/workspace.rs", "#[cfg(test)]\nmod tests { use crate::ui::preflight::tests::{find, window}; }"),
        ("ui/workspace.rs", "#[cfg(test)]\nmod tests { fn f() { super::super::action_catalog::tests::connected(); } }"),
        ("ui/workspace.rs", "#[cfg(test)]\nmod tests { fn f() { action_catalog::tests::connected(); } }"),
        ("ui/workspace.rs", "#[cfg(test)]\nmod tests { fn f() { assert!(crate::ui::preflight::tests::ready()); } }"),
        ("controller/refresh_controller/ingress_tests.rs", "use super::event_loop_tests::fixture;"),
        ("controller/refresh_controller/ingress_tests.rs", "use super::event_loop_tests;"),
        ("controller/state/mixer/tests.rs", "use crate::controller::state::tests::fixtures::*;"),
    ] {
        let found = layout_of(file, source).borrowed_fixtures;
        assert_eq!(found.len(), 1, "{file}: {source}");
    }
}

#[test]
fn a_suite_and_its_owner_may_name_the_suite() {
    for (file, source) in [
        (
            "ui/window/tests/render.rs",
            "use super::*;\nuse super::fixture;",
        ),
        (
            "ui/action_catalog/tests.rs",
            "fn f() { crate::ui::action_catalog::tests::connected(); }",
        ),
        (
            "ui/widgets/audio_card.rs",
            "fn f() {\n#[cfg(test)]\ntests::observe();\n}",
        ),
        (
            "ui/page.rs",
            "#[cfg(test)]\nmod tests { use super::*; use crate::ui::test_support::navigation; }",
        ),
        (
            "ui/navigation.rs",
            "fn f() { NavigationContext::for_borrow_tests(); }",
        ),
        (
            "controller/refresh_controller.rs",
            "use self::event_loop_tests;",
        ),
    ] {
        let found = layout_of(file, source).borrowed_fixtures;
        assert!(found.is_empty(), "{file}: {source} borrowed on {found:?}");
    }
}

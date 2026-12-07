use std::path::Path;

use super::scanner::{
    line_budget, module_files, production_line_count, ratchet, source_violations,
    source_violations_in, src_root, text_match_count, violation_ratchet, Forbidden,
};

fn prefixes<'a>(names: &[&'a str]) -> Vec<Forbidden<'a>> {
    names.iter().copied().map(Forbidden::PathPrefix).collect()
}

#[test]
fn scanner_resumes_after_test_only_syntax() {
    let cases = [
        (
            "import",
            "#[cfg(test)]\nuse crate::fixture;\nuse obws::Client;",
        ),
        (
            "field",
            "struct State {\n#[cfg(test)]\nfixture: usize,\nproduction: obws::Client,\n}",
        ),
        (
            "module",
            "#[cfg(test)]\nmod tests { use obws::Fixture; }\nuse obws::Client;",
        ),
        (
            "impl helper",
            "impl State {\n#[cfg(test)]\nfn fixture() {}\nfn production(_: obws::Client) {}\n}",
        ),
    ];
    let missed: Vec<_> = cases
        .into_iter()
        .filter(|(_, source)| source_violations(source, &prefixes(&["obws"])).len() != 1)
        .map(|(name, _)| name)
        .collect();
    assert!(
        missed.is_empty(),
        "missed production after test-only syntax: {missed:?}"
    );
}

#[test]
fn scanner_exempts_only_cfgs_that_cannot_ship_without_tests() {
    let source = r#"
#[cfg(all(test, feature = "fixtures"))]
use obws::Fixture;
#[cfg(any(test, all(test, unix)))]
use obws::OtherFixture;
#[cfg(not(not(test)))]
use obws::ThirdFixture;
#[cfg(not(test))]
use obws::Production;
#[cfg(any(test, feature = "production"))]
use obws::OptionalProduction;
#[cfg_attr(test, allow(dead_code))]
use obws::AlsoProduction;
#[cfg(unix)]
use obws::PlatformProduction;
"#;
    let lines: Vec<_> = source_violations(source, &prefixes(&["obws"]))
        .into_iter()
        .map(|(line, _)| line)
        .collect();
    assert_eq!(lines, [9, 11, 13, 15]);
}

#[test]
fn scanner_checks_visible_macro_paths_but_not_macro_literals() {
    let cases = [
        "fn build() { callback!(crate::obs::connect()); }",
        "fn build() { log!(error = %crate::obs::status(), \"failed\"); }",
        "macro_rules! build { () => {{ crate::obs::connect() }}; }",
        "items! { use crate::{obs::client::ObsClient as Backend}; }",
    ];
    for source in cases {
        assert_eq!(
            source_violations(source, &prefixes(&["crate::obs"])).len(),
            1,
            "{source}"
        );
    }
    let fixtures = r##"
items! { #[cfg(test)] use crate::obs::Fixture; }
fn explain() { log!("crate::obs::connect()", r#"obws::Client"#); }
"##;
    assert!(source_violations(fixtures, &prefixes(&["crate::obs", "obws"])).is_empty());
}

#[test]
fn scanner_sees_method_calls_inside_macros_that_are_not_rust_expressions() {
    let expose = [Forbidden::MethodCall("expose")];
    for source in [
        "fn f(p: &P) { info!(password = %p.expose(), \"connecting\"); }",
        "fn f(p: &P) { log!(target: \"obs\", p.items.first().expose()); }",
        "fn f(p: &P) { clone!(#[weak] p, move || p.expose::<str>()); }",
    ] {
        assert_eq!(
            source_violations(source, &expose).len(),
            1,
            "scanner missed {source}"
        );
    }
    for source in [
        "fn f(p: &P) { log!(target: \"obs\", p.expose); }",
        "fn f(p: &P) { log!(target: \"obs\", expose(p)); }",
        "fn f(p: &P) { log!(target: \"obs\", 0..expose(p)); }",
        "fn f() { log!(target: \"obs\", \"p.expose()\"); }",
    ] {
        assert!(
            source_violations(source, &expose).is_empty(),
            "scanner flagged {source}"
        );
    }
}

#[test]
fn in_macro_matches_its_term_only_inside_the_named_macros() {
    let expose_in_format = [Forbidden::InMacro {
        macros: &["format", "info"],
        term: &Forbidden::MethodCall("expose"),
    }];
    for source in [
        "fn f(p: &P) -> String { format!(\"{}\", p.expose()) }",
        "fn f(p: &P) -> String { std::format!(\"{x}\", x = p.expose()) }",
        "fn f(p: &P) { tracing::info!(password = %p.expose(), \"connecting\"); }",
        "fn f(p: &P) { info!(\"{}\", vec![p.expose()].len()); }",
    ] {
        assert_eq!(
            source_violations(source, &expose_in_format).len(),
            1,
            "scanner missed {source}"
        );
    }
    for source in [
        "fn f(p: &P) -> &str { p.expose() }",
        "fn f(p: &P) { store(p.expose()); }",
        "fn f(p: &P) { vec![p.expose()]; }",
        "fn f(p: &P) -> String { format!(\"{}\", p.len()) }",
    ] {
        assert!(
            source_violations(source, &expose_in_format).is_empty(),
            "scanner flagged {source}"
        );
    }
}

#[test]
fn scanner_exempts_nested_test_expressions_and_preserves_production_locations() {
    let source =
        "fn build() {\n#[cfg(test)]\n{ crate::obs::fixture(); }\ncrate::obs::connect();\n}";
    assert_eq!(
        source_violations(source, &prefixes(&["crate::obs"])),
        [(4, "crate::obs::connect();".to_string())]
    );
}

#[test]
fn scanner_expands_grouped_imports_before_checking_aliases() {
    let cases = [
        (Forbidden::PathPrefix("obws"), "use obws::{self as protocol, Client as Backend};"),
        (Forbidden::PathPrefix("gtk4"), "use gtk4::{self as toolkit, Widget};"),
        (Forbidden::PathPrefix("adw::"), "use adw::{self as toolkit, Application};"),
        (Forbidden::PathPrefix("glib::"), "use glib::{self as toolkit, MainContext};"),
        (Forbidden::PathPrefix("gio::"), "use gio::{self as toolkit, Action};"),
        (Forbidden::PathPrefix("crate::storage"), "use crate::{domain::Scene, storage::{self as disk, config::AppConfig}};"),
        (Forbidden::AnySegment("AppController"), "use crate::{controller::{app_controller::AppController as Controller}, domain::Scene};"),
        (Forbidden::PathPrefix("crate::obs"), "use crate::{fixture::obs::ObsNamedList, obs::{self as backend, client::ObsClient as Client}};"),
        (Forbidden::PathPrefix("crate::obs"), "use crate::{obs::*};"),
        (Forbidden::PathPrefix("crate::obs"), "fn connect() { crate::obs::client::ObsClient::new(); }"),
    ];
    for (forbidden, source) in cases {
        assert_eq!(
            source_violations(source, &[forbidden]),
            [(1, source.to_string())],
            "{source}"
        );
    }
    assert!(source_violations(
        "use crate::fixture::obs::ObsNamedList;",
        &prefixes(&["crate::obs"])
    )
    .is_empty());
}

#[test]
fn scanner_does_not_treat_comments_or_literals_as_dependencies_or_cfgs() {
    let source = r##"
/* use obws::Client;
   crate::storage::AppConfig */
/// AppController and obws::Client are described here.
const HELP: &str = "#[cfg(test)] use obws::Client; crate::obs::connect()";
const BYTES: &[u8] = br#"gtk4::Widget and adw::Application"#;
fn obws_status() {}
use obws::Client; // This import, not the text above, violates the rule.
"##;
    let offenders = source_violations(
        source,
        &prefixes(&[
            "obws",
            "crate::storage",
            "AppController",
            "crate::obs",
            "gtk4",
            "adw::",
        ]),
    );
    assert_eq!(
        offenders,
        [(
            8,
            "use obws::Client; // This import, not the text above, violates the rule.".to_string()
        )]
    );
}

#[test]
fn scanner_exempts_test_only_imports_fields_variants_and_associated_items() {
    let fixtures = r#"
#[cfg(test)] use obws::Client;
#[cfg(test)] extern crate obws as protocol;
struct State { #[cfg(test)] client: obws::Client }
enum StateKind { #[cfg(test)] Fixture(obws::Client), Production }
impl State { #[cfg(test)] fn fixture(_: obws::Client) {} }
trait Factory { #[cfg(test)] fn fixture() -> obws::Client; }
#[cfg(test)] impl obws::Fixture for State {}
#[cfg(test)] mod tests { use obws::Client; }
fn production() {}
"#;
    assert!(source_violations(fixtures, &prefixes(&["obws"])).is_empty());
    assert!(source_violations("#![cfg(test)]\nuse obws::Client;", &prefixes(&["obws"])).is_empty());
}

#[test]
fn scanner_module_discovery_skips_test_only_out_of_line_fixtures() {
    let source = r#"
#[cfg(test)] #[path = "fixture.rs"] mod tests;
#[path = "production.rs"] mod production;
mod nested {
    #[cfg(test)] mod fixture;
    #[path = "worker.rs"] mod worker;
}
"#;
    let parent = src_root().join("ui");
    let syntax = syn::parse_file(source).unwrap();
    assert_eq!(
        module_files(&parent.join("page.rs"), &syntax),
        [
            parent.join("production.rs"),
            parent.join("page/nested/worker.rs"),
        ]
    );
}

#[test]
fn scanner_resolves_self_and_super_against_the_file_module() {
    let cases = [
        (
            "ui/pages/settings.rs",
            "use super::super::window::apply_color_scheme;",
            "crate::ui::window",
        ),
        (
            "ui/pages/settings.rs",
            "fn build(_: super::super::gtk::Widget) {}",
            "crate::ui::gtk",
        ),
        (
            "ui/pages/settings.rs",
            "fn build() { self::rows::build(); }",
            "crate::ui::pages::settings::rows",
        ),
        (
            "ui/pages/mod.rs",
            "use super::window::{self as shell};",
            "crate::ui::window",
        ),
        (
            "controller/state/audio_presets.rs",
            "use super::*;",
            "crate::controller::state",
        ),
        (
            "controller/state.rs",
            "mod audio { fn f() { super::super::lifecycle::retire(); } }",
            "crate::controller::lifecycle",
        ),
        ("lib.rs", "use self::obs::client;", "crate::obs"),
    ];
    for (file, source, prefix) in cases {
        assert_eq!(
            source_violations_in(Path::new(file), source, &prefixes(&[prefix])).len(),
            1,
            "{file}: {source} should name {prefix}"
        );
    }
}

#[test]
fn scanner_does_not_resolve_receivers_visibilities_or_other_modules() {
    let file = Path::new("ui/pages/settings.rs");
    let cases = [
        ("impl Page { fn f(&self) { self.refresh(); } }", "crate"),
        ("pub(super) fn build() {}", "crate"),
        ("use super::super::window::x;", "crate::ui::pages"),
        ("use rows::build;", "crate"),
        (
            "#[cfg(test)]\nmod tests { use super::super::window::x; }",
            "crate",
        ),
    ];
    for (source, prefix) in cases {
        assert!(
            source_violations_in(file, source, &prefixes(&[prefix])).is_empty(),
            "{source} should not name {prefix}"
        );
    }
}

#[test]
fn path_prefix_except_spares_only_the_allowed_subtree() {
    let kernel_only = [Forbidden::PathPrefixExcept {
        prefix: "crate::domain",
        allowed: &["crate::domain::kernel"],
    }];
    let file = Path::new("domain/kernel/label.rs");
    for source in [
        "use super::super::audio::Level;",
        "use crate::domain::audio::Level;",
    ] {
        assert_eq!(
            source_violations_in(file, source, &kernel_only).len(),
            1,
            "{source}"
        );
    }
    for source in [
        "use super::identity::ObsName;",
        "use crate::domain::kernel::identity::ObsName;",
    ] {
        assert!(
            source_violations_in(file, source, &kernel_only).is_empty(),
            "{source}"
        );
    }
}

#[test]
fn path_prefix_except_spares_every_listed_subtree_and_nothing_outside() {
    let two_infra_modules = [Forbidden::PathPrefixExcept {
        prefix: "crate::infra",
        allowed: &["crate::domain", "crate::infra::i18n", "crate::infra::error"],
    }];
    let file = Path::new("presentation/audio.rs");
    for source in [
        "use crate::infra::sync::lock_or_recover;",
        "use crate::infra::{error::AppError, clock::Now};",
    ] {
        assert_eq!(
            source_violations_in(file, source, &two_infra_modules).len(),
            1,
            "{source}"
        );
    }
    for source in [
        "use crate::infra::i18n::LANGUAGE_LOADER;",
        "use crate::infra::{error::AppError, i18n::LANGUAGE_LOADER};",
        "use crate::domain::audio::Level;",
    ] {
        assert!(
            source_violations_in(file, source, &two_infra_modules).is_empty(),
            "{source}"
        );
    }
}

#[test]
fn scanner_matches_method_calls_by_name_only() {
    let elapsed = [Forbidden::MethodCall("elapsed")];
    for source in [
        "fn f(at: Instant) -> bool { at.elapsed() < D }",
        "fn f(at: Instant) -> bool {\n    at\n        .elapsed()\n        .is_zero()\n}",
        "fn f(at: Instant) { assert!(at.elapsed() < D); }",
        "fn f(s: &S) { s.items.iter().map(|at| at.elapsed()).count(); }",
    ] {
        assert_eq!(
            source_violations(source, &elapsed).len(),
            1,
            "scanner missed {source}"
        );
    }
    for source in [
        "fn f(now: Instant, at: Instant) -> Duration { now.duration_since(at) }",
        "fn f() -> Duration { elapsed() }",
        "fn f(s: &S) -> Duration { s.elapsed }",
        "use crate::clock::elapsed;",
        "#[cfg(test)]\nmod tests { fn f(at: Instant) { at.elapsed(); } }",
    ] {
        assert!(
            source_violations(source, &elapsed).is_empty(),
            "scanner flagged {source}"
        );
    }
}

#[test]
fn violation_ratchet_counts_production_lines_against_ceilings() {
    let lock = [Forbidden::MethodCall("lock")];
    let listed = violation_ratchet("infra/sync.rs", &lock, &[("infra/sync.rs", 1)]);
    assert!(listed.is_empty(), "{listed:?}");
    let raised = violation_ratchet("infra/sync.rs", &lock, &[("infra/sync.rs", 0)]);
    assert!(
        raised.iter().any(|hit| hit.contains("infra/sync.rs")),
        "{raised:?}"
    );
    let unlisted = violation_ratchet("infra/sync.rs", &lock, &[]);
    assert!(
        unlisted.iter().any(|hit| hit.contains("infra/sync.rs")),
        "{unlisted:?}"
    );
}

#[test]
fn ratchet_rejects_a_raised_count_and_an_unlisted_file() {
    let pattern = "fn lock_or_recover";
    let listed = ratchet("infra", pattern, &[("infra/sync.rs", 1)]);
    assert!(listed.is_empty(), "{listed:?}");
    let raised = ratchet("infra", pattern, &[("infra/sync.rs", 0)]);
    assert!(
        raised.iter().any(|hit| hit.contains("infra/sync.rs")),
        "{raised:?}"
    );
    let unlisted = ratchet("infra", pattern, &[]);
    assert!(
        unlisted.iter().any(|hit| hit.contains("infra/sync.rs")),
        "{unlisted:?}"
    );
}

#[test]
fn text_matches_count_across_rustfmt_line_splits() {
    let split =
        "fn f(nav: &Nav) {\n    nav\n        .state\n        .borrow_mut()\n        .clear();\n}";
    assert_eq!(text_match_count(split, ".state.borrow_mut()"), 1);
    assert_eq!(text_match_count(split, "nav.state"), 1);
    assert_eq!(text_match_count(split, ".state.borrow()"), 0);
}

#[test]
fn ratchet_rejects_a_count_below_its_ceiling() {
    let pattern = "fn lock_or_recover";
    let lowered = ratchet("infra", pattern, &[("infra/sync.rs", 2)]);
    assert!(
        lowered.iter().any(|hit| hit.contains("lower it to 1")),
        "{lowered:?}"
    );
    let absent = "pattern that infra/sync.rs never holds";
    let emptied = ratchet("infra/sync.rs", absent, &[("infra/sync.rs", 1)]);
    assert!(
        emptied.iter().any(|hit| hit.contains("remove it")),
        "{emptied:?}"
    );
    let zero = ratchet("infra/sync.rs", absent, &[("infra/sync.rs", 0)]);
    assert!(zero.iter().any(|hit| hit.contains("remove it")), "{zero:?}");
}

#[test]
fn ratchets_reject_a_ceiling_for_a_missing_file() {
    let ceilings = [("infra/sync.rs", 1), ("infra/missing.rs", 1)];
    let lock = [Forbidden::MethodCall("lock")];
    let text = ratchet("infra", "fn lock_or_recover", &ceilings);
    let forbidden = violation_ratchet("infra/sync.rs", &lock, &ceilings);
    let budget = line_budget("infra/sync.rs", &[("infra/missing.rs", 1)], usize::MAX);
    for offenders in [text, forbidden, budget] {
        assert!(
            offenders.iter().any(|hit| hit.contains("infra/missing.rs")),
            "{offenders:?}"
        );
    }
}

#[test]
fn ratchets_reject_a_repeated_row() {
    let ceilings = [("infra/sync.rs", 1), ("infra/sync.rs", 9)];
    let text = ratchet("infra", "fn lock_or_recover", &ceilings);
    let budget = line_budget("infra/sync.rs", &ceilings, usize::MAX);
    for offenders in [text, budget] {
        assert!(
            offenders
                .iter()
                .any(|hit| hit.contains("repeats an earlier row")),
            "{offenders:?}"
        );
    }
}

#[test]
fn violation_ratchet_rejects_a_count_below_its_ceiling() {
    let lock = [Forbidden::MethodCall("lock")];
    let lowered = violation_ratchet("infra/sync.rs", &lock, &[("infra/sync.rs", 2)]);
    assert!(
        lowered.iter().any(|hit| hit.contains("lower it to 1")),
        "{lowered:?}"
    );
}

#[test]
fn production_lines_skip_interleaved_test_only_items() {
    let source = [
        "use std::fmt;",
        "/// Documented fixture.",
        "#[cfg(test)]",
        "use crate::fixture;",
        "struct State {",
        "    count: usize,",
        "}",
        "impl State {",
        "    #[cfg(test)]",
        "    fn fixture() {}",
        "    fn production() {}",
        "}",
        "#[cfg(test)]",
        "mod tests {",
        "    fn helper() {}",
        "}",
        "fn after_tests() {}",
    ]
    .join("\n");
    assert_eq!(production_line_count(&source), 8);
}

#[test]
fn line_budget_rejects_a_listed_file_over_its_ceiling_and_any_file_over_the_cap() {
    let sync =
        production_line_count(&std::fs::read_to_string(src_root().join("infra/sync.rs")).unwrap());
    assert!(line_budget("infra/sync.rs", &[], sync).is_empty());
    let over_cap = line_budget("infra/sync.rs", &[], sync - 1);
    assert!(
        over_cap.iter().any(|hit| hit.contains("infra/sync.rs")),
        "{over_cap:?}"
    );
    let listed = line_budget("infra/sync.rs", &[("infra/sync.rs", sync)], 0);
    assert!(listed.is_empty(), "{listed:?}");
    let raised = line_budget("infra/sync.rs", &[("infra/sync.rs", sync - 1)], usize::MAX);
    assert!(
        raised.iter().any(|hit| hit.contains("infra/sync.rs")),
        "{raised:?}"
    );
}

#[test]
fn line_budget_rejects_a_ceiling_above_the_count_or_within_the_cap() {
    let sync =
        production_line_count(&std::fs::read_to_string(src_root().join("infra/sync.rs")).unwrap());
    let lowered = line_budget("infra/sync.rs", &[("infra/sync.rs", sync + 1)], 0);
    assert!(
        lowered
            .iter()
            .any(|hit| hit.contains(&format!("lower it to {sync}"))),
        "{lowered:?}"
    );
    let within_cap = line_budget("infra/sync.rs", &[("infra/sync.rs", sync)], sync);
    assert!(
        within_cap.iter().any(|hit| hit.contains("remove it")),
        "{within_cap:?}"
    );
}

#[test]
fn scanner_checks_production_string_literals_by_value() {
    let source = r#"
/// Mentions "Banned" in prose only.
const CODE: &str = "Banned";
fn build() { send("Banned"); }
fn traced() { call!(target, "Banned"); }
fn allowed() { send("Allowed"); log!("Banned {}", value); send("Banned and more"); }
#[cfg(test)]
mod tests { const FIXTURE: &str = "Banned"; }
"#;
    let lines: Vec<_> = source_violations(source, &[Forbidden::Literal(|value| value == "Banned")])
        .into_iter()
        .map(|(line, _)| line)
        .collect();
    assert_eq!(lines, [3, 4, 5]);
    assert!(source_violations(source, &prefixes(&["Banned"])).is_empty());
}
#[test]
fn scanner_checks_string_literals_that_only_the_macro_dsl_sees() {
    let source = "fn f() { info!(target: \"obs\", \"Banned\"); }\n";
    let lines: Vec<_> = source_violations(source, &[Forbidden::Literal(|value| value == "Banned")])
        .into_iter()
        .map(|(line, _)| line)
        .collect();
    assert_eq!(lines, [1]);
}
#[test]
fn production_lines_skip_a_test_only_arm() {
    let source = "fn f(v: bool) {\nmatch v {\n#[cfg(test)]\ntrue => {}\n_ => {}\n}\n}";
    assert_eq!(production_line_count(source), 5);
}

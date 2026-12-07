//! What the domain may name inside itself, the time it may not read, the
//! text it may not hold, and how far its items may reach.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::str::FromStr;

use proc_macro2::{Delimiter, TokenStream, TokenTree};

use crate::architecture_tests::scanner::{
    count_ratchet, ratchet, source_files, source_violations, source_violations_in,
    test_source_files, violations, Forbidden,
};

/// Source text that formats or styles a value rather than naming it.
const PRESENTATION_TOKENS: &[&str] = &["fl!(", "LANGUAGE_LOADER", "css_class", "-symbolic"];

/// The domain names concepts; how they read and look lives above it.
///
/// A domain type that formats its own label ties the app's rules to the
/// active locale and the Fluent loader; one that names a CSS class or a GTK
/// icon ties them to the theme. `src/presentation/` owns labels and
/// `src/ui/presenters/` owns classes and icon names. The match is on source
/// text, tests and comments included, so no token may appear at all.
#[test]
fn domain_has_no_presentation() {
    let offenders: Vec<_> = PRESENTATION_TOKENS
        .iter()
        .flat_map(|token| ratchet("domain", token, &[]))
        .collect();

    assert!(
        offenders.is_empty(),
        "src/domain/ returns values; label them in src/presentation/ and \
         give them classes and icons in src/ui/presenters/:\n{}",
        offenders.join("\n")
    );
}

/// Where the domain may measure an age by hand.
///
/// `kernel::observation::fresh_within` is the one freshness rule; an age
/// measured anywhere else is a second rule that will drift from it. The
/// audio alerts' re-evaluation throttle measures an age that is not a
/// freshness decision.
const HAND_MEASURED_AGES: &[(&str, &[(&str, usize)])] = &[
    (
        "checked_duration_since",
        &[("domain/kernel/observation.rs", 1)],
    ),
    (
        "saturating_duration_since",
        &[("domain/diagnostics/health/audio_alerts.rs", 1)],
    ),
    (
        "duration_since",
        &[
            ("domain/program/hotkey/resolver.rs", 1),
            ("domain/diagnostics/health/sustained.rs", 3),
            ("domain/kernel/observation.rs", 1),
            ("domain/diagnostics/health/audio_alerts.rs", 1),
        ],
    ),
];

/// Whether an observation is fresh enough to act on is decided in one place.
/// The match is on source text, tests and comments included.
#[test]
fn domain_measures_freshness_only_through_the_kernel_rule() {
    let offenders: Vec<_> = HAND_MEASURED_AGES
        .iter()
        .flat_map(|(method, ceilings)| ratchet("domain", method, ceilings))
        .collect();

    assert!(
        offenders.is_empty(),
        "judge an observation's age with kernel::observation::fresh_within \
         and a named limit:\n{}",
        offenders.join("\n")
    );
}

/// Every domain file, production and test-only.
fn domain_files() -> Vec<PathBuf> {
    source_files()
        .into_iter()
        .chain(test_source_files())
        .filter(|path| path.starts_with("domain"))
        .collect()
}

/// `pub` keywords in `source` that no `(crate)`, `(super)`, `(self)` or
/// `(in ..)` restriction follows, in items, fields and macro bodies alike.
/// Comments and string literals never count.
fn bare_pub_count(source: &str) -> usize {
    let tokens = TokenStream::from_str(source).expect("architecture scanner requires valid Rust");
    bare_pub_in(tokens)
}

fn bare_pub_in(tokens: TokenStream) -> usize {
    let tokens: Vec<TokenTree> = tokens.into_iter().collect();
    tokens
        .iter()
        .enumerate()
        .map(|(index, token)| match token {
            TokenTree::Group(group) => bare_pub_in(group.stream()),
            TokenTree::Ident(ident) if ident == "pub" => {
                usize::from(!is_visibility_restriction(tokens.get(index + 1)))
            }
            _ => 0,
        })
        .sum()
}

/// Whether `next`, the token after `pub`, restricts it. A parenthesized
/// tuple type, as in `struct S(pub (u8, u8))`, does not.
fn is_visibility_restriction(next: Option<&TokenTree>) -> bool {
    let Some(TokenTree::Group(group)) = next else {
        return false;
    };
    group.delimiter() == Delimiter::Parenthesis
        && matches!(
            group.stream().into_iter().next(),
            Some(TokenTree::Ident(first)) if ["crate", "self", "super", "in"]
                .iter()
                .any(|keyword| first == keyword)
        )
}

/// Domain items say how far they reach: `pub(crate)` for what another
/// module names, private for the rest.
///
/// The crate exports only `run`, so a bare `pub` reaches no further than
/// `pub(crate)`; mixing the two hid which items a context publishes, and
/// ADR 0001 keeps domain visibility at `pub(crate)`. The rule is held at
/// zero, macro bodies and test modules included.
#[test]
fn the_domain_declares_no_bare_pub() {
    let offenders = count_ratchet(&domain_files(), &[], "bare `pub` keywords", |_, source| {
        bare_pub_count(source)
    });

    assert!(
        offenders.is_empty(),
        "Write `pub(crate)` for a domain item another module names, and \
         leave the rest private:\n{}",
        offenders.join("\n")
    );
}

#[test]
fn bare_pub_count_spares_restricted_visibility_and_reads_macro_bodies() {
    for (source, expected) in [
        ("pub fn f() {}", 1),
        ("pub(crate) fn f() {}", 0),
        ("pub(super) struct S;", 0),
        ("pub(self) struct S;", 0),
        ("pub(in crate::domain) struct S;", 0),
        ("pub(crate) struct S(pub u8);", 1),
        ("struct S(pub (u8, u8));", 1),
        ("struct S { pub(crate) a: u8, pub b: u8 }", 1),
        ("macro_rules! m { () => { pub struct S; }; }", 1),
        (
            "/// pub fn f() {}\n// pub fn g() {}\nconst S: &str = \"pub fn h\";",
            0,
        ),
    ] {
        assert_eq!(bare_pub_count(source), expected, "{source}");
    }
}

/// One module under `src/domain/` and the other domain modules it may name.
struct ContextEdges {
    /// The module under `src/domain/`, such as `workspace`.
    module: &'static str,
    /// Other modules under `src/domain/` this one may import.
    may_import: &'static [&'static str],
}

/// The domain context map: every edge between modules of `src/domain/`.
///
/// ADR 0001 names the contexts and the shared kernel (`kernel` and
/// `revision`), which every context may use. The shared kernel depends on
/// nothing else in the domain: a kernel that imported, say, operator actions
/// would pull that context into every other one that names an OBS object.
/// Above it the map is a DAG, from Session (`connection`) up to Control,
/// Diagnostics and Reporting, so a rule moved into the wrong context fails
/// here instead of tangling two models. `workspace` may name `outputs`
/// because `workspace/request.rs` carries `OutputStatus`.
const DOMAIN_CONTEXT_EDGES: &[ContextEdges] = &[
    ContextEdges {
        module: "kernel",
        may_import: &[],
    },
    ContextEdges {
        module: "revision",
        may_import: &[],
    },
    ContextEdges {
        module: "connection",
        may_import: &["kernel", "revision"],
    },
    ContextEdges {
        module: "program",
        may_import: &["kernel", "revision", "connection"],
    },
    ContextEdges {
        module: "outputs",
        may_import: &["kernel", "revision", "connection"],
    },
    ContextEdges {
        module: "audio",
        may_import: &["kernel", "revision", "connection"],
    },
    ContextEdges {
        module: "workspace",
        may_import: &[
            "kernel",
            "revision",
            "connection",
            "program",
            "outputs",
            "audio",
        ],
    },
    ContextEdges {
        module: "control",
        may_import: &[
            "kernel",
            "revision",
            "connection",
            "program",
            "outputs",
            "audio",
            "workspace",
        ],
    },
    ContextEdges {
        module: "curation",
        may_import: &["kernel", "revision", "program"],
    },
    ContextEdges {
        module: "diagnostics",
        may_import: &[
            "kernel",
            "revision",
            "connection",
            "program",
            "outputs",
            "audio",
            "workspace",
            "curation",
        ],
    },
    ContextEdges {
        module: "reporting",
        may_import: &["kernel", "revision", "connection", "outputs", "diagnostics"],
    },
    ContextEdges {
        module: "appearance",
        may_import: &["kernel", "revision"],
    },
];

impl ContextEdges {
    /// The `crate::` paths this module may name inside the domain: its own
    /// and the ones its row lists.
    fn allowed_paths(&self) -> Vec<String> {
        std::iter::once(self.module)
            .chain(self.may_import.iter().copied())
            .map(|module| format!("crate::domain::{module}"))
            .collect()
    }

    /// Production lines in this module that name a domain module its row
    /// does not list. A module is `name.rs` and the `name/` directory beside
    /// it; `Path::starts_with` matches whole components, so each needs its
    /// own scope.
    fn offenders(&self) -> Vec<String> {
        let allowed = self.allowed_paths();
        let allowed: Vec<&str> = allowed.iter().map(String::as_str).collect();
        let forbidden = [outside_the_domain_modules(&allowed)];
        let mut offenders = violations(&format!("domain/{}", self.module), &forbidden, &[]);
        offenders.extend(violations(
            &format!("domain/{}.rs", self.module),
            &forbidden,
            &[],
        ));
        offenders
    }
}

/// Any path into `src/domain/` that none of `allowed` spares.
fn outside_the_domain_modules<'a>(allowed: &'a [&'a str]) -> Forbidden<'a> {
    Forbidden::PathPrefixExcept {
        prefix: "crate::domain",
        allowed,
    }
}

fn context_row(module: &str) -> &'static ContextEdges {
    DOMAIN_CONTEXT_EDGES
        .iter()
        .find(|row| row.module == module)
        .unwrap_or_else(|| panic!("domain module `{module}` has no DOMAIN_CONTEXT_EDGES row"))
}

/// Every module `module` depends on, directly or through another row.
fn reachable_from(module: &str) -> BTreeSet<&'static str> {
    let mut reached = BTreeSet::new();
    let mut pending = context_row(module).may_import.to_vec();
    while let Some(next) = pending.pop() {
        if reached.insert(next) {
            pending.extend_from_slice(context_row(next).may_import);
        }
    }
    reached
}

/// Each domain module names only the domain modules its row lists.
///
/// The scanner resolves `super::` to `crate::`, so a relative path into
/// another context is caught like an absolute one.
#[test]
fn domain_modules_import_only_what_the_context_map_allows() {
    let offences: Vec<_> = DOMAIN_CONTEXT_EDGES
        .iter()
        .filter_map(|row| {
            let offenders = row.offenders();
            (!offenders.is_empty()).then(|| {
                format!(
                    "src/domain/{}/ may import only {:?} from the domain. Move \
                     the shared concept into the kernel, keep it in its \
                     context, or change DOMAIN_CONTEXT_EDGES and ADR 0001 \
                     together:\n{}",
                    row.module,
                    row.may_import,
                    offenders.join("\n")
                )
            })
        })
        .collect();

    assert!(offences.is_empty(), "{}", offences.join("\n\n"));
}

/// A new context gets a row before it can import anything, so no module of
/// the domain escapes the map.
#[test]
fn every_domain_module_has_one_context_row() {
    let modules: BTreeSet<String> = source_files()
        .iter()
        .filter_map(|path| path.strip_prefix("domain").ok()?.components().next())
        .map(|first| {
            let first = first.as_os_str().to_string_lossy();
            first.strip_suffix(".rs").unwrap_or(&first).to_owned()
        })
        .filter(|module| module != "mod")
        .collect();
    let rows: BTreeSet<String> = DOMAIN_CONTEXT_EDGES
        .iter()
        .map(|row| row.module.to_owned())
        .collect();

    assert_eq!(
        rows.len(),
        DOMAIN_CONTEXT_EDGES.len(),
        "a domain module has two DOMAIN_CONTEXT_EDGES rows"
    );
    assert_eq!(
        rows, modules,
        "DOMAIN_CONTEXT_EDGES must hold one row per module under src/domain/"
    );
}

/// Two contexts that reach each other are one model with two names; the
/// map stays a DAG.
#[test]
fn the_domain_context_map_has_no_cycle() {
    for row in DOMAIN_CONTEXT_EDGES {
        assert!(
            !reachable_from(row.module).contains(row.module),
            "`{}` reaches itself through DOMAIN_CONTEXT_EDGES",
            row.module
        );
    }
}

/// The real Operating workspace row spares its own modules and the contexts
/// below it, and refuses Control, which sits above it, however the path is
/// written.
#[test]
fn the_workspace_row_refuses_the_control_context() {
    let allowed = context_row("workspace").allowed_paths();
    let allowed: Vec<&str> = allowed.iter().map(String::as_str).collect();
    let forbidden = [outside_the_domain_modules(&allowed)];
    let file = std::path::Path::new("domain/workspace/source.rs");
    for source in [
        "use crate::domain::kernel::identity::SceneRef;",
        "use crate::domain::program::scene::Scene;",
        "use super::request::SourceRequest;",
        "use crate::infra::error::AppError;",
    ] {
        assert!(
            source_violations_in(file, source, &forbidden).is_empty(),
            "the workspace row should allow {source}"
        );
    }
    for source in [
        "use crate::domain::control;",
        "use crate::domain::control::ControlAction;",
        "use super::super::control::resolution::resolve;",
        "use crate::domain::{program::Scene, control::ControlAction};",
        "fn f(_: crate::domain::reporting::Report) {}",
    ] {
        assert!(
            !source_violations_in(file, source, &forbidden).is_empty(),
            "the workspace row should refuse {source}"
        );
    }
}

/// Ways the domain could read the clock through the one `infra::clock`
/// type it may name. `LAYER_RULES` refuses the rest of `infra::clock`.
const CLOCK_CAPTURE: &[Forbidden] = &[Forbidden::PathSuffix("Now::capture")];

/// The domain takes `Now` as a value; it never takes the reading itself.
///
/// A rule that captured the time would judge one event at several times and
/// leave its tests no fixed time to pass. The caller captures `Now` where
/// its GTK callback starts and passes it in.
#[test]
fn the_domain_never_captures_the_time() {
    let offenders = violations("domain", CLOCK_CAPTURE, &[]);

    assert!(
        offenders.is_empty(),
        "Take a `Now` parameter instead of calling `Now::capture` under \
         src/domain/:\n{}",
        offenders.join("\n")
    );
}

#[test]
fn clock_capture_ban_matches_imported_and_qualified_paths() {
    for source in [
        "fn f() { let _ = Now::capture(); }",
        "fn f() { let _ = crate::infra::clock::Now::capture(); }",
    ] {
        assert!(
            !source_violations(source, CLOCK_CAPTURE).is_empty(),
            "scanner missed {source}"
        );
    }
    assert!(
        source_violations("fn f(now: Now) -> u64 { now.unix_ms }", CLOCK_CAPTURE).is_empty(),
        "scanner flagged a `Now` parameter"
    );
}

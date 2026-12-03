//! Application state takes the time it is given.

use crate::architecture_tests::scanner::{
    source_violations, violation_ratchet, violations, Forbidden,
};

const CLOCK_READS: &[Forbidden] = &[
    Forbidden::PathSuffix("Instant::now"),
    Forbidden::PathSuffix("SystemTime::now"),
    Forbidden::PathSuffix("clock::unix_ms"),
    Forbidden::PathSuffix("Now::capture"),
];

/// `elapsed()` reads the clock inside the call. The method is matched by
/// name, whatever the receiver's type.
const ELAPSED_READS: &[Forbidden] = &[
    Forbidden::MethodCall("elapsed"),
    Forbidden::PathSuffix("Instant::elapsed"),
    Forbidden::PathSuffix("SystemTime::elapsed"),
];

/// Production lines that read the clock through `elapsed()` today, per file.
/// Each one takes a `now` instead; then its row goes.
const CLOCK_METHOD_CALLS: &[(&str, usize)] = &[("controller/state.rs", 3)];

/// Application state takes the time; it never reads a clock.
///
/// Reducers that read `Instant::now()` or `unix_ms()` themselves stamped
/// one event with several times and left their tests nothing to fix. A GTK
/// entry point captures `infra::clock::Now` once and passes it in.
/// `elapsed()` reads already in the tree are held to
/// [`CLOCK_METHOD_CALLS`]; a file without a row may hold none. The two
/// scopes cover `state.rs` and the `state/` directory, because
/// `Path::starts_with` matches whole components.
#[test]
fn app_state_never_reads_a_clock() {
    let mut offenders = Vec::new();
    for scope in ["controller/state", "controller/state.rs"] {
        offenders.extend(violations(scope, CLOCK_READS, &[]));
        offenders.extend(violation_ratchet(scope, ELAPSED_READS, CLOCK_METHOD_CALLS));
    }

    assert!(
        offenders.is_empty(),
        "Take an `infra::clock::Now` parameter instead of reading a clock \
         (`elapsed()` included) under src/controller/state; capture it where \
         the GTK callback starts:\n{}",
        offenders.join("\n")
    );
}

#[test]
fn clock_read_ban_matches_qualified_and_imported_paths() {
    for source in [
        "fn f() { let _ = Instant::now(); }",
        "fn f() { let _ = std::time::SystemTime::now(); }",
        "use crate::infra::clock::unix_ms;",
        "use crate::infra::clock::{unix_ms, Now};",
        "fn f() { let _ = crate::infra::clock::unix_ms(); }",
        "fn f() { let _ = Now::capture(); }",
    ] {
        assert!(
            !source_violations(source, CLOCK_READS).is_empty(),
            "scanner missed {source}"
        );
    }
    for source in [
        "use crate::infra::clock::Now;",
        "fn f(now: Now) -> u64 { let unix_ms = now.unix_ms; unix_ms }",
        "fn f(at: Instant) -> Option<Instant> { Some(at) }",
    ] {
        assert!(
            source_violations(source, CLOCK_READS).is_empty(),
            "scanner flagged {source}"
        );
    }
}

#[test]
fn elapsed_read_ban_matches_method_calls_and_qualified_paths() {
    for source in [
        "fn f(at: Instant) -> bool { at.elapsed() < D }",
        "fn f(at: Instant) -> Duration { Instant::elapsed(&at) }",
        "fn f(at: SystemTime) { let _ = std::time::SystemTime::elapsed(&at); }",
    ] {
        assert!(
            !source_violations(source, ELAPSED_READS).is_empty(),
            "scanner missed {source}"
        );
    }
    for source in [
        "fn f(now: Instant, at: Instant) -> Duration { now.duration_since(at) }",
        "fn f(now: Instant, at: Instant) -> Duration { now.saturating_duration_since(at) }",
    ] {
        assert!(
            source_violations(source, ELAPSED_READS).is_empty(),
            "scanner flagged {source}"
        );
    }
}

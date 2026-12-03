//! Application state takes the time it is given.

use crate::architecture_tests::scanner::{source_violations, violations, Forbidden};

const CLOCK_READS: &[Forbidden] = &[
    Forbidden::PathSuffix("Instant::now"),
    Forbidden::PathSuffix("SystemTime::now"),
    Forbidden::PathSuffix("clock::unix_ms"),
    Forbidden::PathSuffix("Now::capture"),
];

/// Application state takes the time; it never reads a clock.
///
/// Reducers that read `Instant::now()` or `unix_ms()` themselves stamped
/// one event with several times and left their tests nothing to fix. A GTK
/// entry point captures `infra::clock::Now` once and passes it in. The two
/// scopes cover `state.rs` and the `state/` directory, because
/// `Path::starts_with` matches whole components.
#[test]
fn app_state_never_reads_a_clock() {
    let mut offenders = violations("controller/state", CLOCK_READS, &[]);
    offenders.extend(violations("controller/state.rs", CLOCK_READS, &[]));

    assert!(
        offenders.is_empty(),
        "Take an `infra::clock::Now` parameter instead of reading a clock \
         under src/controller/state; capture it where the GTK callback \
         starts:\n{}",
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

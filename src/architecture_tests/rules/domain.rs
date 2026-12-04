//! What the domain may name inside itself, and the text it may not hold.

use crate::architecture_tests::scanner::{ratchet, violations, Forbidden};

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

/// The shared kernel is the one part of the domain every context depends on.
///
/// It stays small only while it depends on no context of its own. A kernel
/// that imports, say, operator actions would pull that context into every
/// other one that names an OBS object.
///
/// Scopes match whole path components, so the module root `kernel.rs` is
/// scanned on its own. The scanner resolves `super::` to `crate::`, so a
/// relative path to another domain module is caught like an absolute one.
#[test]
fn the_domain_kernel_depends_on_no_other_domain_module() {
    let outside_the_kernel = [Forbidden::PathPrefixExcept {
        prefix: "crate::domain",
        allowed: &["crate::domain::kernel"],
    }];
    let mut offenders = violations("domain/kernel.rs", &outside_the_kernel, &[]);
    offenders.extend(violations("domain/kernel", &outside_the_kernel, &[]));

    assert!(
        offenders.is_empty(),
        "src/domain/kernel.rs and src/domain/kernel/ must not depend on the \
         rest of src/domain/. Move \
         the shared concept into the kernel, or keep it in its context:\n{}",
        offenders.join("\n")
    );
}

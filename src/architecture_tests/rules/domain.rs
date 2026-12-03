//! What the domain may depend on, inside and out.

use crate::architecture_tests::scanner::{ratchet, violations, Forbidden};

use super::{crate_modules, GTK};

/// Domain types stay free of GTK and of the OBS protocol.
///
/// `src/domain/` holds what the app is about — scenes, roles, audio levels,
/// output state. If a widget type or a protocol type reaches in there, the
/// concepts stop being testable without a display or a running OBS, and
/// the app's own vocabulary starts being shaped by its dependencies.
#[test]
fn domain_types_depend_on_neither_gtk_nor_obs() {
    let mut forbidden = GTK.to_vec();
    forbidden.push(Forbidden::PathPrefix("obws"));
    let offenders = violations("domain", &forbidden, &[]);

    assert!(
        offenders.is_empty(),
        "src/domain/ must not depend on GTK or on `obws`; convert at the \
         adapter boundary instead:\n{}",
        offenders.join("\n")
    );
}

/// The domain is the innermost layer.
///
/// Every other module may use domain types; the domain uses none of them.
/// That is what lets a rule about scenes or audio be tested by calling it.
#[test]
fn domain_is_innermost() {
    let offenders = violations(
        "domain",
        &crate_modules(&[
            "crate::controller",
            "crate::ui",
            "crate::obs",
            "crate::storage",
            "crate::services",
            "crate::state",
            "crate::presentation",
        ]),
        &[],
    );

    assert!(
        offenders.is_empty(),
        "src/domain/ must not depend on any outer module. Move the shared \
         concept into the domain, or pass the value in:\n{}",
        offenders.join("\n")
    );
}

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
        allowed: "crate::domain::kernel",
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

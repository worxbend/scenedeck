//! Dependency directions between the layers around the domain.

use crate::architecture_tests::scanner::{violations, Forbidden};

use super::{crate_modules, GTK};

/// Services stay free of GTK.
///
/// `src/services/` is pure logic over domain snapshots — fader debouncing,
/// meter levels, scene hotkey resolution. Keeping GTK out is what
/// lets those rules be tested by calling them, with no display, no main
/// loop, and no widget tree to assemble first.
#[test]
fn services_hold_no_gtk() {
    let offenders = violations("services", GTK, &[]);

    assert!(
        offenders.is_empty(),
        "src/services/ must not depend on GTK. A service decides what is \
         true; a widget decides how to show it:\n{}",
        offenders.join("\n")
    );
}

/// Neither the domain nor the services know how anything is stored.
///
/// `src/storage/` owns the serde representations, the file layout, and the
/// keyring. Its types convert to domain snapshots at the boundary. If the
/// dependency ran the other way, changing the shape of `config.json` would
/// mean editing the rules of the application.
#[test]
fn domain_and_services_do_not_reach_into_storage() {
    let storage = [Forbidden::PathPrefix("crate::storage")];
    let mut offenders = violations("domain", &storage, &[]);
    offenders.extend(violations("services", &storage, &[]));

    assert!(
        offenders.is_empty(),
        "src/domain/ and src/services/ must not depend on src/storage/. \
         Convert a storage type into a domain snapshot and pass that \
         instead:\n{}",
        offenders.join("\n")
    );
}

/// Background layers stay off GTK.
///
/// Controller, storage and OBS code run on Tokio or the blocking pool. GTK
/// objects are main-thread only, so a widget or `glib` handle here is a
/// threading bug waiting for a caller. Results cross back as `AppEvent`.
#[test]
fn background_layers_hold_no_gtk_or_ui() {
    let mut forbidden = GTK.to_vec();
    forbidden.push(Forbidden::PathPrefix("crate::ui"));
    let mut offenders = violations("controller", &forbidden, &[]);
    offenders.extend(violations("storage", &forbidden, &[]));
    offenders.extend(violations("obs", &forbidden, &[]));

    assert!(
        offenders.is_empty(),
        "src/controller/, src/storage/ and src/obs/ must not depend on GTK \
         or src/ui/. Send an `AppEvent` and let the GTK thread apply it:\n{}",
        offenders.join("\n")
    );
}

/// Storage persists domain snapshots and knows nothing above them.
///
/// `src/storage/` is called by the controller and by GTK-side persistence.
/// An import back into either, or into the OBS adapter or a service, makes
/// the file format depend on runtime orchestration.
#[test]
fn storage_depends_only_on_domain_and_infra() {
    let offenders = violations(
        "storage",
        &crate_modules(&[
            "crate::controller",
            "crate::obs",
            "crate::services",
            "crate::ui",
            "crate::state",
        ]),
        &[],
    );

    assert!(
        offenders.is_empty(),
        "src/storage/ may depend on src/domain/ and src/infra/ only. Take \
         the value as a parameter instead of reaching for its owner:\n{}",
        offenders.join("\n")
    );
}

/// Localized labels sit above the domain and below everything that shows them.
///
/// The controller writes labels into the activity log, so they cannot live
/// in `src/ui/`; they cannot live in the domain either, or every rule would
/// depend on the active locale. `src/presentation/` reads domain values and
/// the Fluent loader; it never reaches GTK or the layers that orchestrate.
#[test]
fn presentation_is_gtk_free() {
    let mut forbidden = GTK.to_vec();
    forbidden.extend(crate_modules(&[
        "crate::ui",
        "crate::controller",
        "crate::state",
        "crate::storage",
        "crate::obs",
        "crate::services",
    ]));
    let offenders = violations("presentation", &forbidden, &[]);

    assert!(
        offenders.is_empty(),
        "src/presentation/ may depend on src/domain/ and infra::i18n only. \
         Translate the domain value; let the caller decide where the text \
         goes:\n{}",
        offenders.join("\n")
    );
}

/// The layers under presentation return values, never localized text.
///
/// Services, storage and the OBS adapter hand domain values up; whoever shows
/// or logs them picks the words. `domain_is_innermost` covers the domain.
#[test]
fn nothing_below_presentation_uses_it() {
    let presentation = crate_modules(&["crate::presentation"]);
    let mut offenders = violations("services", &presentation, &[]);
    offenders.extend(violations("storage", &presentation, &[]));
    offenders.extend(violations("obs", &presentation, &[]));

    assert!(
        offenders.is_empty(),
        "src/services/, src/storage/ and src/obs/ must not depend on \
         src/presentation/. Return the domain value and let the caller \
         label it:\n{}",
        offenders.join("\n")
    );
}

/// Infrastructure is a leaf that every layer may use.
///
/// Presentation calls `fl!` through `infra::i18n`, and the domain returns
/// `infra::error`.
/// When `i18n::init` took `domain::appearance::Language`, domain and infra
/// imported each other. Infra now takes plain values, such as a locale tag,
/// and the caller derives them from its own types.
#[test]
fn infra_is_a_leaf() {
    let offenders = violations(
        "infra",
        &crate_modules(&[
            "crate::domain",
            "crate::services",
            "crate::storage",
            "crate::obs",
            "crate::controller",
            "crate::state",
            "crate::ui",
            "crate::presentation",
        ]),
        &[],
    );

    assert!(
        offenders.is_empty(),
        "src/infra/ must not depend on any application module. Take a plain \
         value as a parameter and let the caller convert its own type:\n{}",
        offenders.join("\n")
    );
}

/// Services compute over domain snapshots and nothing else.
///
/// A service that reads storage, calls OBS or touches the controller or
/// UI is no longer a pure decision; it becomes a second orchestrator.
#[test]
fn services_depend_only_on_domain() {
    let offenders = violations(
        "services",
        &crate_modules(&[
            "crate::controller",
            "crate::ui",
            "crate::obs",
            "crate::storage",
            "crate::state",
        ]),
        &[],
    );

    assert!(
        offenders.is_empty(),
        "src/services/ may depend on src/domain/ (and src/infra/) only. Have \
         the caller fetch the data and pass the snapshot in:\n{}",
        offenders.join("\n")
    );
}

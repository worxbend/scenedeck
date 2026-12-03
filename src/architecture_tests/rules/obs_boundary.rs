//! The OBS adapter boundary: `obws`, request names and the adapter's own imports.

use crate::architecture_tests::scanner::{violations, Forbidden};

use super::crate_modules;

#[test]
fn ui_never_reaches_the_obs_adapter_directly() {
    let offenders = violations("ui", &[Forbidden::PathPrefix("crate::obs")], &[]);
    assert!(
        offenders.is_empty(),
        "UI must dispatch an AppCommand through NavigationContext, not call src/obs/ directly:\n{}",
        offenders.join("\n")
    );
}

/// The OBS WebSocket library stays inside the OBS adapter.
///
/// Keeping `obws` in one module is what makes the protocol replaceable and
/// keeps protocol details out of code that decides what the app should do.
/// This had already been broken once: the controller's event loop matched
/// raw `obws` event variants and carried its own copy of the mapping that
/// `obs/mapper.rs` already owned.
#[test]
fn only_the_obs_adapter_imports_obws() {
    let offenders = violations("", &[Forbidden::PathPrefix("obws")], &["obs"]);

    assert!(
        offenders.is_empty(),
        "`obws` may only be used inside src/obs/. Wrap it in `ObsClient`, \
         `ObsEventStream`, or a `mapper` function and hand a domain type \
         across the boundary instead:\n{}",
        offenders.join("\n")
    );
}

/// Verbs that open an obs-websocket `requestType`.
const OBS_REQUEST_VERBS: &[&str] = &[
    "Broadcast",
    "Call",
    "Create",
    "Duplicate",
    "Get",
    "Offset",
    "Open",
    "Pause",
    "Press",
    "Remove",
    "Resume",
    "Save",
    "Send",
    "Set",
    "Sleep",
    "Split",
    "Start",
    "Stop",
    "Toggle",
    "Trigger",
];

/// Names shaped like an OBS request that obs-websocket does not define.
const NOT_OBS_REQUESTS: &[&str] = &[
    // The xdg-desktop-portal GlobalShortcuts method.
    "CreateSession",
];

fn looks_like_obs_request(value: &str) -> bool {
    let shaped = OBS_REQUEST_VERBS.iter().any(|verb| {
        value.strip_prefix(verb).is_some_and(|object| {
            object.starts_with(|c: char| c.is_ascii_uppercase())
                && object.chars().all(|c| c.is_ascii_alphanumeric())
        })
    });
    shaped && !NOT_OBS_REQUESTS.contains(&value)
}

/// OBS request names stay inside the OBS adapter.
///
/// A control asks `ObsCapabilities` whether OBS accepts the request it
/// sends. Request names used to be spelled in the UI and checked against
/// the raw list OBS advertised, through five look-alike helpers, where a
/// typo silently disabled a control.
#[test]
fn obs_request_names_stay_in_the_obs_adapter() {
    let offenders = violations("", &[Forbidden::Literal(looks_like_obs_request)], &["obs"]);

    assert!(
        offenders.is_empty(),
        "Spell OBS request names only inside src/obs/. Gate a control on an \
         `ObsCapability` and map its request in `obs/mapper/capabilities.rs`:\n{}",
        offenders.join("\n")
    );
}

#[test]
fn obs_request_shape_matches_requests_but_not_other_names() {
    for request in [
        "SetInputMute",
        "GetSourceScreenshot",
        "TriggerStudioModeTransition",
    ] {
        assert!(looks_like_obs_request(request), "{request}");
    }
    for other in [
        "CreateSession",
        "Settings",
        "Set",
        "SetInput Mute",
        "set-input-mute",
    ] {
        assert!(!looks_like_obs_request(other), "{other}");
    }
}

/// The OBS adapter sits under the application, not beside it.
///
/// `src/obs/` translates the protocol into domain types. If it reaches up
/// into the controller, the UI, storage or a service, the protocol layer
/// starts deciding application policy, and no fake OBS can stand in for it
/// without dragging that policy along.
#[test]
fn obs_adapter_depends_only_on_domain_and_infra() {
    let offenders = violations(
        "obs",
        &crate_modules(&[
            "crate::controller",
            "crate::ui",
            "crate::storage",
            "crate::services",
            "crate::state",
        ]),
        &[],
    );

    assert!(
        offenders.is_empty(),
        "src/obs/ may depend on src/domain/ and src/infra/ only. Map to a \
         domain type and let the controller decide what to do with it:\n{}",
        offenders.join("\n")
    );
}

//! The OBS adapter boundary: `obws` and OBS request names stay inside it,
//! and the mapper stays private to `obs`.

mod signatures;

use crate::architecture_tests::scanner::{source_violations, violations, Forbidden};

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

const MAPPER_PATHS: &[Forbidden<'static>] = &[
    Forbidden::PathPrefix("crate::obs::mapper"),
    Forbidden::PathPrefix("obs::mapper"),
];

/// The protocol mapper is private to the OBS adapter.
///
/// `obs/mapper` is where `obws` values become domain values. A caller
/// outside `src/obs/` that names it depends on the protocol crate's shape.
#[test]
fn the_mapper_is_reached_only_from_the_obs_adapter() {
    let offenders = violations("", MAPPER_PATHS, &["obs"]);

    assert!(
        offenders.is_empty(),
        "Call the mapper only from src/obs/. Hand a domain value to the \
         controller instead:\n{}",
        offenders.join("\n")
    );
}

#[test]
fn naming_the_mapper_outside_obs_fails_the_rule() {
    assert!(
        !source_violations("use crate::obs::mapper::map_event;", MAPPER_PATHS).is_empty(),
        "crate::obs::mapper"
    );
    assert!(
        !source_violations("fn f() { obs::mapper::map_scenes(); }", MAPPER_PATHS).is_empty(),
        "obs::mapper"
    );
    assert!(
        source_violations("fn f() { let _ = mapper; }", MAPPER_PATHS).is_empty(),
        "a bare mapper name is not the adapter module"
    );
}

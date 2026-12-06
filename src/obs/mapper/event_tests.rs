//! Every OBS event `map_event` names, decoded from its wire frame, and the
//! `ObsEvent` it becomes.

use std::collections::BTreeSet;

use serde_json::{json, Value};

use super::map_event;
use crate::domain::audio::gain::{Decibels, LinearGain};
use crate::domain::audio::meter::{ChannelLevel, InputLevels};
use crate::domain::kernel::identity::{InputRef, ObsUuid, SceneRef};
use crate::domain::outputs::output::{OutputRunState, OutputStatus};
use crate::obs::event::ObsEvent;

const UUID: &str = "00000000-0000-0000-0000-000000000001";
const NIL_UUID: &str = "00000000-0000-0000-0000-000000000000";

/// Defines `OBS_EVENT_KINDS`, one name per `ObsEvent` variant, and `kind`,
/// which names an event's variant. `kind` matches without a wildcard, so a
/// new variant does not compile until it is listed here, and the list always
/// holds exactly one name per variant.
macro_rules! obs_event_kinds {
    ($($name:literal => $variant:pat),+ $(,)?) => {
        const OBS_EVENT_KINDS: &[&str] = &[$($name),+];

        fn kind(event: &ObsEvent) -> &'static str {
            match event {
                $($variant => $name),+
            }
        }
    };
}

obs_event_kinds! {
    "StreamStatusUpdated" => ObsEvent::StreamStatusUpdated(_),
    "RecordStatusUpdated" => ObsEvent::RecordStatusUpdated(_),
    "CurrentProgramSceneChanged" => ObsEvent::CurrentProgramSceneChanged(_),
    "InputMuteChanged" => ObsEvent::InputMuteChanged { .. },
    "InputVolumeChanged" => ObsEvent::InputVolumeChanged { .. },
    "InputLevelsUpdated" => ObsEvent::InputLevelsUpdated(_),
    "InputsChanged" => ObsEvent::InputsChanged,
    "SceneItemsChanged" => ObsEvent::SceneItemsChanged,
    "SceneItemVisibilityChanged" => ObsEvent::SceneItemVisibilityChanged,
    "CurrentProfileChanged" => ObsEvent::CurrentProfileChanged(_),
    "ProfileListChanged" => ObsEvent::ProfileListChanged(_),
    "CurrentSceneCollectionChanged" => ObsEvent::CurrentSceneCollectionChanged(_),
    "SceneCollectionListChanged" => ObsEvent::SceneCollectionListChanged(_),
    "SceneListChanged" => ObsEvent::SceneListChanged,
    "SceneRenamed" => ObsEvent::SceneRenamed { .. },
    "ControlsChanged" => ObsEvent::ControlsChanged,
    "StudioModeChanged" => ObsEvent::StudioModeChanged(_),
    "VirtualCameraChanged" => ObsEvent::VirtualCameraChanged(_),
    "ReplaySaved" => ObsEvent::ReplaySaved(_),
    "CollectionChanging" => ObsEvent::CollectionChanging,
    "Ignored" => ObsEvent::Ignored,
}

/// `fields` with the input identity OBS sends beside them.
fn input(fields: Value) -> Value {
    merged(json!({"inputName":"Mic","inputUuid":UUID}), fields)
}

/// `fields` with the scene identity OBS sends beside them.
fn scene(fields: Value) -> Value {
    merged(json!({"sceneName":"Live","sceneUuid":UUID}), fields)
}

fn merged(mut identity: Value, fields: Value) -> Value {
    if let (Some(target), Value::Object(extra)) = (identity.as_object_mut(), fields) {
        target.extend(extra);
    }
    identity
}

fn scene_ref(name: &str) -> SceneRef {
    SceneRef {
        name: name.to_owned(),
        uuid: ObsUuid::parse(UUID),
    }
}

fn input_ref(name: &str) -> InputRef {
    InputRef {
        name: name.to_owned(),
        uuid: ObsUuid::parse(UUID),
    }
}

/// One wire frame per row: event type, event data, and the expected event.
fn cases() -> Vec<(&'static str, Value, ObsEvent)> {
    let started = "OBS_WEBSOCKET_OUTPUT_STARTED";
    let filter = json!({"sourceName":"Mic","filterName":"Gate"});
    vec![
        (
            "StreamStateChanged",
            json!({"outputActive":true,"outputState":started}),
            ObsEvent::StreamStatusUpdated(OutputStatus::active()),
        ),
        (
            "RecordStateChanged",
            json!({"outputActive":false,"outputState":"OBS_WEBSOCKET_OUTPUT_PAUSED","outputPath":null}),
            ObsEvent::RecordStatusUpdated(OutputStatus::new(true, OutputRunState::Paused)),
        ),
        (
            "RecordFileChanged",
            json!({"newOutputPath":"/rec/part-2.mkv"}),
            ObsEvent::RecordStatusUpdated(OutputStatus::active_with_detail("/rec/part-2.mkv")),
        ),
        (
            "CurrentProgramSceneChanged",
            scene(json!({})),
            ObsEvent::CurrentProgramSceneChanged(scene_ref("Live")),
        ),
        (
            "InputMuteStateChanged",
            input(json!({"inputMuted":true})),
            ObsEvent::InputMuteChanged {
                input: input_ref("Mic"),
                muted: true,
            },
        ),
        (
            "InputVolumeChanged",
            input(json!({"inputVolumeMul":0.5,"inputVolumeDb":-6.0})),
            ObsEvent::InputVolumeChanged {
                input: input_ref("Mic"),
                volume_mul: LinearGain::new(0.5),
                volume_db: Decibels::new(-6.0),
            },
        ),
        (
            "InputVolumeMeters",
            json!({"inputs":[{"inputName":"Mic","inputLevelsMul":[[1.0,1.0,1.0]]}]}),
            ObsEvent::InputLevelsUpdated(vec![InputLevels {
                input: "Mic".into(),
                valid: true,
                channels: vec![ChannelLevel {
                    magnitude_db: Decibels::new(0.0),
                    peak_db: Decibels::new(0.0),
                    input_peak_db: Decibels::new(0.0),
                }],
            }]),
        ),
        (
            "InputCreated",
            input(json!({"inputKind":"mock","unversionedInputKind":"mock",
                "inputSettings":{},"defaultInputSettings":{}})),
            ObsEvent::InputsChanged,
        ),
        ("InputRemoved", input(json!({})), ObsEvent::InputsChanged),
        (
            "InputNameChanged",
            json!({"inputUuid":UUID,"oldInputName":"Mic","inputName":"Voice"}),
            ObsEvent::InputsChanged,
        ),
        (
            "SceneItemCreated",
            scene(json!({"sourceName":"Mic","sourceUuid":UUID,"sceneItemId":1,"sceneItemIndex":0})),
            ObsEvent::SceneItemsChanged,
        ),
        (
            "SceneItemRemoved",
            scene(json!({"sourceName":"Mic","sourceUuid":UUID,"sceneItemId":1})),
            ObsEvent::SceneItemsChanged,
        ),
        (
            "SceneItemListReindexed",
            scene(json!({"sceneItems":[{"sceneItemId":1,"sceneItemIndex":0}]})),
            ObsEvent::SceneItemsChanged,
        ),
        (
            "SceneItemEnableStateChanged",
            scene(json!({"sceneItemId":1,"sceneItemEnabled":false})),
            ObsEvent::SceneItemVisibilityChanged,
        ),
        (
            "CurrentProfileChanged",
            json!({"profileName":"Show"}),
            ObsEvent::CurrentProfileChanged("Show".into()),
        ),
        (
            "ProfileListChanged",
            json!({"profiles":["Show","Rehearsal"]}),
            ObsEvent::ProfileListChanged(vec!["Show".into(), "Rehearsal".into()]),
        ),
        (
            "CurrentSceneCollectionChanged",
            json!({"sceneCollectionName":"Main"}),
            ObsEvent::CurrentSceneCollectionChanged("Main".into()),
        ),
        (
            "SceneCollectionListChanged",
            json!({"sceneCollections":["Main","Backup"]}),
            ObsEvent::SceneCollectionListChanged(vec!["Main".into(), "Backup".into()]),
        ),
        (
            "SceneListChanged",
            json!({"scenes":[{"sceneName":"Live","sceneIndex":0}]}),
            ObsEvent::SceneListChanged,
        ),
        (
            "SceneNameChanged",
            json!({"sceneUuid":UUID,"oldSceneName":"Camera","sceneName":"Guest"}),
            ObsEvent::SceneRenamed {
                uuid: ObsUuid::parse(UUID),
                old: "Camera".into(),
                new: "Guest".into(),
            },
        ),
        (
            "SceneNameChanged",
            json!({"sceneUuid":NIL_UUID,"oldSceneName":"Camera","sceneName":"Guest"}),
            ObsEvent::SceneRenamed {
                uuid: None,
                old: "Camera".into(),
                new: "Guest".into(),
            },
        ),
        (
            "ReplayBufferSaved",
            json!({"savedReplayPath":"/replays/goal.mkv"}),
            ObsEvent::ReplaySaved("/replays/goal.mkv".into()),
        ),
        (
            "CurrentSceneCollectionChanging",
            json!({"sceneCollectionName":"Main"}),
            ObsEvent::CollectionChanging,
        ),
        (
            "StudioModeStateChanged",
            json!({"studioModeEnabled":true}),
            ObsEvent::StudioModeChanged(true),
        ),
        (
            "VirtualcamStateChanged",
            json!({"outputActive":true,"outputState":started}),
            ObsEvent::VirtualCameraChanged(Some(true)),
        ),
        (
            "VirtualcamStateChanged",
            json!({"outputActive":false,"outputState":"OBS_WEBSOCKET_OUTPUT_STOPPED"}),
            ObsEvent::VirtualCameraChanged(Some(false)),
        ),
        // A transitioning camera has no settled state to show yet.
        (
            "VirtualcamStateChanged",
            json!({"outputActive":false,"outputState":"OBS_WEBSOCKET_OUTPUT_STARTING"}),
            ObsEvent::VirtualCameraChanged(None),
        ),
        (
            "SceneTransitionEnded",
            json!({"transitionName":"Fade","transitionUuid":UUID}),
            ObsEvent::Ignored,
        ),
        (
            "ReplayBufferStateChanged",
            json!({"outputActive":true,"outputState":started}),
            ObsEvent::ControlsChanged,
        ),
        (
            "CurrentPreviewSceneChanged",
            scene(json!({})),
            ObsEvent::ControlsChanged,
        ),
        (
            "CurrentSceneTransitionChanged",
            json!({"transitionName":"Fade","transitionUuid":UUID}),
            ObsEvent::ControlsChanged,
        ),
        (
            "CurrentSceneTransitionDurationChanged",
            json!({"transitionDuration":300}),
            ObsEvent::ControlsChanged,
        ),
        (
            "SourceFilterCreated",
            merged(
                filter.clone(),
                json!({"filterKind":"noise_gate_filter","filterIndex":0,
                    "filterSettings":{},"defaultFilterSettings":{}}),
            ),
            ObsEvent::ControlsChanged,
        ),
        (
            "SourceFilterRemoved",
            filter.clone(),
            ObsEvent::ControlsChanged,
        ),
        (
            "SourceFilterEnableStateChanged",
            merged(filter.clone(), json!({"filterEnabled":false})),
            ObsEvent::ControlsChanged,
        ),
        (
            "SourceFilterNameChanged",
            json!({"sourceName":"Mic","oldFilterName":"Gate","filterName":"Noise gate"}),
            ObsEvent::ControlsChanged,
        ),
        (
            "SourceFilterSettingsChanged",
            merged(filter, json!({"filterSettings":{}})),
            ObsEvent::ControlsChanged,
        ),
        (
            "SourceFilterListReindexed",
            json!({"sourceName":"Mic","filters":[{"filterEnabled":true,"filterIndex":0,
                "filterKind":"gain_filter","filterName":"Gain","filterSettings":{}}]}),
            ObsEvent::ControlsChanged,
        ),
        (
            "InputSettingsChanged",
            input(json!({"inputSettings":{}})),
            ObsEvent::ControlsChanged,
        ),
        (
            "InputAudioBalanceChanged",
            input(json!({"inputAudioBalance":0.5})),
            ObsEvent::ControlsChanged,
        ),
        (
            "InputAudioSyncOffsetChanged",
            input(json!({"inputAudioSyncOffset":120})),
            ObsEvent::ControlsChanged,
        ),
        (
            "InputAudioTracksChanged",
            input(json!({"inputAudioTracks":{"1":true}})),
            ObsEvent::ControlsChanged,
        ),
        (
            "InputAudioMonitorTypeChanged",
            input(json!({"monitorType":"OBS_MONITORING_TYPE_MONITOR_ONLY"})),
            ObsEvent::ControlsChanged,
        ),
        (
            "MediaInputPlaybackStarted",
            input(json!({})),
            ObsEvent::ControlsChanged,
        ),
        (
            "MediaInputPlaybackEnded",
            input(json!({})),
            ObsEvent::ControlsChanged,
        ),
        (
            "MediaInputActionTriggered",
            input(json!({"mediaAction":"OBS_WEBSOCKET_MEDIA_INPUT_ACTION_PAUSE"})),
            ObsEvent::ControlsChanged,
        ),
    ]
}

fn decoded(event_type: &str, data: Value) -> obws::events::Event {
    serde_json::from_value(json!({"eventType":event_type,"eventData":data}))
        .unwrap_or_else(|error| panic!("{event_type}: {error}"))
}

/// The `Event::` variants `map_event` names, read from its source, so an
/// event added to the mapper without a case fails the coverage test.
fn events_map_event_names() -> BTreeSet<String> {
    let source = include_str!("event.rs");
    let start = source.find("fn map_event(").unwrap();
    let body = &source[start..];
    let body = &body[..body.find("\n}\n").unwrap()];
    let is_ident = |c: char| c.is_ascii_alphanumeric() || c == '_';
    body.match_indices("Event::")
        // `ObsEvent::` also contains the marker; only bare `Event::` counts.
        .filter(|(at, _)| !body[..*at].ends_with(is_ident))
        .map(|(at, marker)| {
            body[at + marker.len()..]
                .chars()
                .take_while(|c| is_ident(*c))
                .collect()
        })
        .collect()
}

#[test]
fn every_mapped_event_decodes_from_its_wire_frame_to_its_obs_event() {
    for (event_type, data, expected) in cases() {
        assert_eq!(
            map_event(decoded(event_type, data)),
            expected,
            "{event_type}"
        );
    }
}

#[test]
fn every_event_the_mapper_names_has_a_case() {
    let covered: BTreeSet<String> = cases()
        .into_iter()
        .map(|(event_type, _, _)| event_type.to_owned())
        .collect();

    assert_eq!(covered, events_map_event_names());
}

#[test]
fn every_obs_event_variant_comes_from_some_case() {
    let produced: BTreeSet<_> = cases()
        .iter()
        .map(|(_, _, expected)| kind(expected))
        .collect();
    let kinds: BTreeSet<_> = OBS_EVENT_KINDS.iter().copied().collect();

    assert_eq!(kinds.len(), OBS_EVENT_KINDS.len(), "a kind is listed twice");
    assert_eq!(produced, kinds);
}

#[test]
fn unmapped_and_unknown_events_are_ignored() {
    for (event_type, data) in [
        (
            "SceneTransitionStarted",
            json!({"transitionName":"Fade","transitionUuid":UUID}),
        ),
        ("ExitStarted", Value::Null),
        // obws 0.15 decodes an unknown type only without data.
        ("EventFromAFutureObs", Value::Null),
    ] {
        assert_eq!(
            map_event(decoded(event_type, data)),
            ObsEvent::Ignored,
            "{event_type}"
        );
    }
}

//! The wire contract of every operator command: the request each
//! `ControlAction` arm sends to OBS, with its exact `requestData`.

use serde_json::{json, Value};

use crate::domain::audio::command::AudioCommand;
use crate::domain::audio::gain::VolumeDb;
use crate::domain::audio::settings::{AudioBalance, AudioMonitoring, AudioSyncOffset, AudioTracks};
use crate::domain::control::ControlAction;
use crate::domain::outputs::command::OutputCommand;
use crate::domain::program::command::ProgramCommand;
use crate::domain::program::studio::TransitionDuration;
use crate::domain::test_support::workspace::scene_item_id;
use crate::domain::workspace::command::{MediaAction, SourceCommand};
use crate::obs::testing::scripted::mock_client;
use crate::obs::testing::wire::request_data;

/// Defines `COMMAND_ARMS`, one name per `ControlAction` arm, and `arm`, which
/// names the arm an action takes. `arm` matches without a wildcard, so a new
/// command variant does not compile until it is listed here, and the list
/// always holds exactly one name per variant.
macro_rules! command_arms {
    ($($name:literal => $arm:pat),+ $(,)?) => {
        const COMMAND_ARMS: &[&str] = &[$($name),+];

        fn arm(action: &ControlAction) -> &'static str {
            match action {
                $($arm => $name),+
            }
        }
    };
}

command_arms! {
    "Program::ActivateScene" => ControlAction::Program(ProgramCommand::ActivateScene { .. }),
    "Program::SetStudioMode" => ControlAction::Program(ProgramCommand::SetStudioMode(_)),
    "Program::SetProgram" => ControlAction::Program(ProgramCommand::SetProgram(_)),
    "Program::Take" => ControlAction::Program(ProgramCommand::Take),
    "Program::SetTransition" => ControlAction::Program(ProgramCommand::SetTransition(_)),
    "Program::SetTransitionDuration" =>
        ControlAction::Program(ProgramCommand::SetTransitionDuration(_)),
    "Output::SetRecordingPaused" => ControlAction::Output(OutputCommand::SetRecordingPaused(_)),
    "Output::SplitRecording" => ControlAction::Output(OutputCommand::SplitRecording),
    "Output::RecordChapter" => ControlAction::Output(OutputCommand::RecordChapter(_)),
    "Output::SetReplayActive" => ControlAction::Output(OutputCommand::SetReplayActive(_)),
    "Output::SaveReplay" => ControlAction::Output(OutputCommand::SaveReplay),
    "Output::SetVirtualCamera" => ControlAction::Output(OutputCommand::SetVirtualCamera(_)),
    "Source::SetItemEnabled" => ControlAction::Source(SourceCommand::SetItemEnabled { .. }),
    "Source::Media" => ControlAction::Source(SourceCommand::Media { .. }),
    "Source::SeekMedia" => ControlAction::Source(SourceCommand::SeekMedia { .. }),
    "Source::SetFilterEnabled" => ControlAction::Source(SourceCommand::SetFilterEnabled { .. }),
    "Source::SetText" => ControlAction::Source(SourceCommand::SetText { .. }),
    "Audio::Mute" => ControlAction::Audio(AudioCommand::Mute { .. }),
    "Audio::Volume" => ControlAction::Audio(AudioCommand::Volume { .. }),
    "Audio::Monitoring" => ControlAction::Audio(AudioCommand::Monitoring { .. }),
    "Audio::SyncOffset" => ControlAction::Audio(AudioCommand::SyncOffset { .. }),
    "Audio::Balance" => ControlAction::Audio(AudioCommand::Balance { .. }),
    "Audio::Tracks" => ControlAction::Audio(AudioCommand::Tracks { .. }),
}

/// One command and the single write OBS must receive for it.
struct WireCase {
    action: ControlAction,
    /// Reads the arm makes before it writes, each with OBS's answer, in order.
    reads: Vec<(&'static str, Value)>,
    request_type: &'static str,
    /// The exact `requestData`; `Value::Null` when the request carries none.
    request_data: Value,
}

impl WireCase {
    fn new(action: impl Into<ControlAction>, request_type: &'static str, data: Value) -> Self {
        Self {
            action: action.into(),
            reads: Vec::new(),
            request_type,
            request_data: data,
        }
    }

    fn after_reads(mut self, reads: Vec<(&'static str, Value)>) -> Self {
        self.reads = reads;
        self
    }
}

/// Run the case against a mock OBS that expects exactly its reads and then
/// its write, and assert the write's `requestData`.
async fn assert_sends(case: WireCase) {
    let label = format!("{:?}", case.action);
    let mut script = case.reads;
    script.push((case.request_type, json!({})));
    let (client, server) = mock_client(script).await;

    client
        .execute_control(&case.action)
        .await
        .unwrap_or_else(|error| panic!("{label}: {error}"));

    let requests = server.finish().await;
    let write = requests.last().unwrap();
    assert_eq!(write["d"]["requestType"], case.request_type, "{label}");
    assert_eq!(*request_data(write), case.request_data, "{label}");
}

async fn assert_all_send(cases: Vec<WireCase>) {
    for case in cases {
        assert_sends(case).await;
    }
}

fn program_cases() -> Vec<WireCase> {
    let activate = |studio_enabled| ProgramCommand::ActivateScene {
        scene: "Live".into(),
        studio_enabled,
    };
    let studio_mode = |enabled: bool| {
        vec![(
            "GetStudioModeEnabled",
            json!({"studioModeEnabled": enabled}),
        )]
    };
    vec![
        WireCase::new(
            activate(false),
            "SetCurrentProgramScene",
            json!({"sceneName":"Live"}),
        )
        .after_reads(studio_mode(false)),
        WireCase::new(
            activate(true),
            "SetCurrentPreviewScene",
            json!({"sceneName":"Live"}),
        )
        .after_reads(studio_mode(true)),
        WireCase::new(
            ProgramCommand::SetStudioMode(true),
            "SetStudioModeEnabled",
            json!({"studioModeEnabled":true}),
        ),
        WireCase::new(
            ProgramCommand::SetProgram("Live".into()),
            "SetCurrentProgramScene",
            json!({"sceneName":"Live"}),
        ),
        WireCase::new(
            ProgramCommand::Take,
            "TriggerStudioModeTransition",
            Value::Null,
        ),
        WireCase::new(
            ProgramCommand::SetTransition("Fade".into()),
            "SetCurrentSceneTransition",
            json!({"transitionName":"Fade"}),
        ),
        WireCase::new(
            ProgramCommand::SetTransitionDuration(TransitionDuration::try_from(300).unwrap()),
            "SetCurrentSceneTransitionDuration",
            json!({"transitionDuration":300}),
        ),
    ]
}

fn output_cases() -> Vec<WireCase> {
    vec![
        WireCase::new(
            OutputCommand::SetRecordingPaused(true),
            "PauseRecord",
            Value::Null,
        ),
        WireCase::new(
            OutputCommand::SetRecordingPaused(false),
            "ResumeRecord",
            Value::Null,
        ),
        WireCase::new(
            OutputCommand::SplitRecording,
            "SplitRecordFile",
            Value::Null,
        ),
        WireCase::new(
            OutputCommand::RecordChapter("Intro".into()),
            "CreateRecordChapter",
            json!({"chapterName":"Intro"}),
        ),
        // A blank name lets OBS number the chapter itself.
        WireCase::new(
            OutputCommand::RecordChapter("  ".into()),
            "CreateRecordChapter",
            json!({"chapterName":null}),
        ),
        WireCase::new(
            OutputCommand::SetReplayActive(true),
            "StartReplayBuffer",
            Value::Null,
        ),
        WireCase::new(
            OutputCommand::SetReplayActive(false),
            "StopReplayBuffer",
            Value::Null,
        ),
        WireCase::new(OutputCommand::SaveReplay, "SaveReplayBuffer", Value::Null),
        WireCase::new(
            OutputCommand::SetVirtualCamera(true),
            "StartVirtualCam",
            Value::Null,
        ),
        WireCase::new(
            OutputCommand::SetVirtualCamera(false),
            "StopVirtualCam",
            Value::Null,
        ),
    ]
}

fn source_cases() -> Vec<WireCase> {
    let media = [
        (MediaAction::Play, "OBS_WEBSOCKET_MEDIA_INPUT_ACTION_PLAY"),
        (MediaAction::Pause, "OBS_WEBSOCKET_MEDIA_INPUT_ACTION_PAUSE"),
        (MediaAction::Stop, "OBS_WEBSOCKET_MEDIA_INPUT_ACTION_STOP"),
        (
            MediaAction::Restart,
            "OBS_WEBSOCKET_MEDIA_INPUT_ACTION_RESTART",
        ),
        (MediaAction::Next, "OBS_WEBSOCKET_MEDIA_INPUT_ACTION_NEXT"),
        (
            MediaAction::Previous,
            "OBS_WEBSOCKET_MEDIA_INPUT_ACTION_PREVIOUS",
        ),
    ]
    .into_iter()
    .map(|(action, wire)| {
        WireCase::new(
            SourceCommand::Media {
                input: "Clip".into(),
                action,
            },
            "TriggerMediaInputAction",
            json!({"inputName":"Clip","mediaAction":wire}),
        )
    });
    let fixed = [
        WireCase::new(
            SourceCommand::SetItemEnabled {
                owner: "Live".into(),
                item_id: scene_item_id(7),
                enabled: true,
            },
            "SetSceneItemEnabled",
            json!({"sceneName":"Live","sceneItemId":7,"sceneItemEnabled":true}),
        ),
        WireCase::new(
            SourceCommand::SeekMedia {
                input: "Clip".into(),
                position_ms: 2500,
            },
            "SetMediaInputCursor",
            json!({"inputName":"Clip","mediaCursor":2500}),
        )
        .after_reads(vec![(
            "GetMediaInputStatus",
            json!({"mediaState":"OBS_MEDIA_STATE_PLAYING","mediaDuration":5000,"mediaCursor":0}),
        )]),
        WireCase::new(
            SourceCommand::SetFilterEnabled {
                input: "Mic".into(),
                filter: "Gate".into(),
                enabled: true,
            },
            "SetSourceFilterEnabled",
            json!({"sourceName":"Mic","filterName":"Gate","filterEnabled":true}),
        ),
        WireCase::new(
            SourceCommand::SetText {
                input: "Caption".into(),
                text: "New".into(),
            },
            "SetInputSettings",
            json!({"inputName":"Caption","inputSettings":{"text":"New"},"overlay":true}),
        )
        .after_reads(vec![
            (
                "GetInputSettings",
                json!({"inputKind":"text_ft2_source_v2","inputSettings":{"text":"Old"}}),
            ),
            (
                "GetInputDefaultSettings",
                json!({"defaultInputSettings":{}}),
            ),
        ]),
    ];
    media.chain(fixed).collect()
}

fn audio_cases() -> Vec<WireCase> {
    let monitoring = [
        (AudioMonitoring::Off, "OBS_MONITORING_TYPE_NONE"),
        (
            AudioMonitoring::MonitorOnly,
            "OBS_MONITORING_TYPE_MONITOR_ONLY",
        ),
        (
            AudioMonitoring::MonitorAndOutput,
            "OBS_MONITORING_TYPE_MONITOR_AND_OUTPUT",
        ),
    ]
    .into_iter()
    .map(|(monitor, wire)| {
        WireCase::new(
            AudioCommand::Monitoring {
                input: "Mic".into(),
                monitor,
            },
            "SetInputAudioMonitorType",
            json!({"inputName":"Mic","monitorType":wire}),
        )
    });
    let fixed = [
        WireCase::new(
            AudioCommand::Mute {
                input: "Mic".into(),
                muted: true,
            },
            "SetInputMute",
            json!({"inputName":"Mic","inputMuted":true}),
        ),
        WireCase::new(
            AudioCommand::Volume {
                input: "Mic".into(),
                db: VolumeDb::try_from(0.0).unwrap(),
            },
            "SetInputVolume",
            json!({"inputName":"Mic","inputVolumeMul":1.0}),
        ),
        WireCase::new(
            AudioCommand::SyncOffset {
                input: "Mic".into(),
                offset: AudioSyncOffset::try_from(120).unwrap(),
            },
            "SetInputAudioSyncOffset",
            json!({"inputName":"Mic","inputAudioSyncOffset":120}),
        ),
        WireCase::new(
            AudioCommand::Balance {
                input: "Mic".into(),
                balance: AudioBalance::try_from(0.25).unwrap(),
            },
            "SetInputAudioBalance",
            json!({"inputName":"Mic","inputAudioBalance":0.25}),
        ),
        WireCase::new(
            AudioCommand::Tracks {
                input: "Mic".into(),
                tracks: AudioTracks::from([true, false, true, false, false, true]),
            },
            "SetInputAudioTracks",
            json!({"inputName":"Mic","inputAudioTracks":
                {"1":true,"2":false,"3":true,"4":false,"5":false,"6":true}}),
        ),
    ];
    monitoring.chain(fixed).collect()
}

#[test]
fn every_command_arm_has_a_wire_case() {
    let covered: std::collections::BTreeSet<_> = [
        program_cases(),
        output_cases(),
        source_cases(),
        audio_cases(),
    ]
    .into_iter()
    .flatten()
    .map(|case| arm(&case.action))
    .collect();
    let arms: std::collections::BTreeSet<_> = COMMAND_ARMS.iter().copied().collect();

    assert_eq!(arms.len(), COMMAND_ARMS.len(), "an arm is listed twice");
    assert_eq!(covered, arms);
}

#[tokio::test]
async fn every_program_command_sends_its_request() {
    assert_all_send(program_cases()).await;
}

#[tokio::test]
async fn every_output_command_sends_its_request() {
    assert_all_send(output_cases()).await;
}

#[tokio::test]
async fn every_source_command_sends_its_request() {
    assert_all_send(source_cases()).await;
}

#[tokio::test]
async fn every_audio_command_sends_its_request() {
    assert_all_send(audio_cases()).await;
}

#[tokio::test]
async fn profile_and_scene_collection_switches_send_the_chosen_name() {
    let (client, server) = mock_client(vec![
        ("SetCurrentProfile", json!({})),
        ("SetCurrentSceneCollection", json!({})),
    ])
    .await;

    client.set_current_profile("Show").await.unwrap();
    client.set_current_scene_collection("Main").await.unwrap();

    let requests = server.finish().await;
    assert_eq!(*request_data(&requests[1]), json!({"profileName":"Show"}));
    assert_eq!(
        *request_data(&requests[2]),
        json!({"sceneCollectionName":"Main"})
    );
}

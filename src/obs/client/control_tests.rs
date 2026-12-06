use super::*;
use crate::domain::audio::gain::{VolumeDb, FADER_RANGE};
use crate::domain::{
    audio::command::AudioCommand,
    control::ControlAction,
    outputs::command::OutputCommand,
    program::command::ProgramCommand,
    program::studio::StudioMode,
    test_support::workspace::scene_item_id,
    workspace::command::{MediaAction, SourceCommand},
    workspace::source::InventoryReadWarning,
};
use crate::obs::testing::client_ext::ObsClientTestExt;
use crate::obs::testing::scripted::{mock_client, ScriptedObs};
use crate::obs::testing::wire::{request_data, Reply};
use serde_json::json;

#[tokio::test]
async fn directional_actions_preserve_scene_item_owner_and_explicit_state() {
    let (client, server) = mock_client(vec![
        ("SetSceneItemEnabled", json!({})),
        ("PauseRecord", json!({})),
        ("ResumeRecord", json!({})),
        ("StartReplayBuffer", json!({})),
        ("TriggerMediaInputAction", json!({})),
    ])
    .await;
    client
        .execute_control(&ControlAction::Source(SourceCommand::SetItemEnabled {
            owner: "Nested group".into(),
            item_id: scene_item_id(42),
            enabled: false,
        }))
        .await
        .unwrap();
    client
        .execute_control(&ControlAction::Output(OutputCommand::SetRecordingPaused(
            true,
        )))
        .await
        .unwrap();
    client
        .execute_control(&ControlAction::Output(OutputCommand::SetRecordingPaused(
            false,
        )))
        .await
        .unwrap();
    client
        .execute_control(&ControlAction::Output(OutputCommand::SetReplayActive(true)))
        .await
        .unwrap();
    client
        .execute_control(&ControlAction::Source(SourceCommand::Media {
            input: "Clip".into(),
            action: MediaAction::Pause,
        }))
        .await
        .unwrap();
    let requests = server.finish().await;
    assert_eq!(
        *request_data(&requests[1]),
        json!({"sceneName":"Nested group","sceneItemId":42,"sceneItemEnabled":false})
    );
    assert_eq!(
        request_data(&requests[5])["mediaAction"],
        "OBS_WEBSOCKET_MEDIA_INPUT_ACTION_PAUSE"
    );
}

#[tokio::test]
async fn control_snapshot_lists_scenes_in_switcher_order() {
    let scene = |index: u64, name: &str| {
        let uuid = format!("00000000-0000-0000-0000-00000000000{index}");
        json!({"sceneIndex": index, "sceneName": name, "sceneUuid": uuid})
    };
    let (client, server) = ScriptedObs::by_type([
        (
            "GetSceneList",
            Reply::Ok(json!({
                "scenes": [scene(0, "Bottom"), scene(1, "Middle"), scene(2, "Top")],
                "currentProgramSceneName": "Top",
                "currentProgramSceneUuid": "00000000-0000-0000-0000-000000000002",
                "currentPreviewSceneName": "Middle",
                "currentPreviewSceneUuid": "00000000-0000-0000-0000-000000000001"
            })),
        ),
        (
            "GetStudioModeEnabled",
            Reply::Ok(json!({"studioModeEnabled": true})),
        ),
        ("GetSceneTransitionList", Reply::err(604)),
        ("GetCurrentSceneTransition", Reply::err(604)),
        ("GetReplayBufferStatus", Reply::err(604)),
        ("GetLastReplayBufferReplay", Reply::err(604)),
        ("GetVirtualCamStatus", Reply::err(604)),
    ])
    .connect()
    .await;

    let snapshot = client.get_control_snapshot(None, false).await.unwrap();
    let inventory = client.get_scene_inventory().await.unwrap();

    let names: Vec<_> = snapshot.scenes.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(names, ["Top", "Middle", "Bottom"]);
    assert_eq!(snapshot.scenes, inventory.scenes);
    assert_eq!(snapshot.studio.program.as_deref(), Some("Top"));
    assert_eq!(
        snapshot.studio.mode,
        StudioMode::On {
            preview: Some("Middle".into())
        }
    );
    assert_eq!(snapshot.scene.as_deref(), Some("Top"));
    server.finish().await;
}

/// A Preview means something only while Studio Mode is on, so a read keeps
/// one only when it knows Studio Mode is on.
#[tokio::test]
async fn control_snapshot_drops_the_preview_unless_studio_mode_is_on() {
    const SCENE_UUID: &str = "00000000-0000-0000-0000-000000000001";
    for (studio_mode, expected) in [
        (
            Reply::Ok(json!({"studioModeEnabled": false})),
            StudioMode::Off,
        ),
        (Reply::err(604), StudioMode::Unknown),
    ] {
        let (client, server) = ScriptedObs::by_type([
            (
                "GetSceneList",
                Reply::Ok(json!({
                    "scenes": [{"sceneIndex": 0, "sceneName": "Next", "sceneUuid": SCENE_UUID}],
                    "currentProgramSceneName": "Next",
                    "currentProgramSceneUuid": SCENE_UUID,
                    "currentPreviewSceneName": "Next",
                    "currentPreviewSceneUuid": SCENE_UUID
                })),
            ),
            ("GetStudioModeEnabled", studio_mode),
            ("GetSceneTransitionList", Reply::err(604)),
            ("GetCurrentSceneTransition", Reply::err(604)),
            ("GetReplayBufferStatus", Reply::err(604)),
            ("GetLastReplayBufferReplay", Reply::err(604)),
            ("GetVirtualCamStatus", Reply::err(604)),
        ])
        .connect()
        .await;

        let snapshot = client.get_control_snapshot(None, false).await.unwrap();

        assert_eq!(snapshot.studio.mode, expected);
        server.finish().await;
    }
}

#[tokio::test(start_paused = true)]
async fn control_snapshot_overlaps_independent_reads() {
    let delay = std::time::Duration::from_millis(50);
    let (client, server) = ScriptedObs::by_type(successful_snapshot_reads())
        .delaying_replies(delay)
        .connect()
        .await;

    let started = tokio::time::Instant::now();
    let snapshot = client.get_control_snapshot(None, false).await.unwrap();
    let elapsed = started.elapsed();

    assert_eq!(snapshot.replay_active, Some(true));
    assert_eq!(
        snapshot.last_replay_path.as_deref(),
        Some("/tmp/replay.mp4")
    );
    assert_eq!(snapshot.virtual_camera_active, Some(false));
    assert_eq!(snapshot.studio.transitions.len(), 1);
    assert!(snapshot.warnings.is_empty(), "{:?}", snapshot.warnings);
    assert!(
        elapsed >= delay && elapsed < delay * 3,
        "seven serial {delay:?} reads would take {:?}, got {elapsed:?}",
        delay * 7
    );
    server.finish().await;
}

#[tokio::test]
async fn control_snapshot_reports_a_failed_optional_read() {
    let (client, server) = ScriptedObs::by_type([
        scene_list_reply(),
        ("GetStudioModeEnabled", Reply::err(702)),
        ("GetSceneTransitionList", Reply::err(205)),
        ("GetCurrentSceneTransition", transition_reply()),
        ("GetReplayBufferStatus", Reply::err(604)),
        ("GetLastReplayBufferReplay", Reply::err(501)),
        ("GetVirtualCamStatus", Reply::err(604)),
    ])
    .connect()
    .await;

    let snapshot = client.get_control_snapshot(None, false).await.unwrap();

    assert_eq!(snapshot.studio.mode, StudioMode::Unknown);
    assert_eq!(snapshot.replay_active, None);
    assert_eq!(snapshot.last_replay_path, None);
    assert_eq!(snapshot.virtual_camera_active, None);
    assert!(snapshot.studio.transition.is_some());
    let failed = failed_reads(&snapshot.warnings);
    assert!(failed
        .iter()
        .any(|detail| detail.contains("GetStudioModeEnabled")));
    assert!(failed
        .iter()
        .any(|detail| detail.contains("GetSceneTransitionList")));
    assert!(failed
        .iter()
        .all(|detail| !detail.contains("GetReplayBufferStatus")
            && !detail.contains("GetLastReplayBufferReplay")
            && !detail.contains("GetVirtualCamStatus")));
    server.finish().await;
}

#[tokio::test]
async fn control_snapshot_reports_an_unexpected_replay_status_failure() {
    let (client, server) = ScriptedObs::by_type([
        scene_list_reply(),
        (
            "GetStudioModeEnabled",
            Reply::Ok(json!({"studioModeEnabled": false})),
        ),
        ("GetSceneTransitionList", Reply::err(604)),
        ("GetCurrentSceneTransition", Reply::err(604)),
        ("GetReplayBufferStatus", Reply::err(702)),
        ("GetLastReplayBufferReplay", Reply::err(702)),
        ("GetVirtualCamStatus", Reply::err(702)),
    ])
    .connect()
    .await;

    let snapshot = client.get_control_snapshot(None, false).await.unwrap();

    assert_eq!(snapshot.replay_active, None);
    let failed = failed_reads(&snapshot.warnings);
    for request in [
        "GetReplayBufferStatus",
        "GetLastReplayBufferReplay",
        "GetVirtualCamStatus",
    ] {
        assert!(
            failed.iter().any(|detail| detail.contains(request)),
            "{request} missing from {failed:?}"
        );
    }
    server.finish().await;
}

fn failed_reads(warnings: &[InventoryReadWarning]) -> Vec<&str> {
    warnings
        .iter()
        .map(|warning| match warning {
            InventoryReadWarning::ReadFailed { detail } => detail.as_str(),
            other => panic!("optional snapshot read produced {other:?}"),
        })
        .collect()
}

fn scene_list_reply() -> (&'static str, Reply) {
    (
        "GetSceneList",
        Reply::Ok(json!({
            "scenes": [{
                "sceneIndex": 0,
                "sceneName": "Program",
                "sceneUuid": "00000000-0000-0000-0000-000000000001"
            }],
            "currentProgramSceneName": "Program",
            "currentProgramSceneUuid": "00000000-0000-0000-0000-000000000001"
        })),
    )
}

fn transition_reply() -> Reply {
    Reply::Ok(json!({
        "transitionName": "Fade",
        "transitionUuid": "00000000-0000-0000-0000-000000000001",
        "transitionKind": "fade_transition",
        "transitionFixed": false,
        "transitionDuration": 300,
        "transitionConfigurable": true,
        "transitionSettings": null,
    }))
}

fn successful_snapshot_reads() -> [(&'static str, Reply); 7] {
    [
        scene_list_reply(),
        (
            "GetStudioModeEnabled",
            Reply::Ok(json!({"studioModeEnabled": false})),
        ),
        (
            "GetSceneTransitionList",
            Reply::Ok(json!({
                "transitions": [{
                    "transitionName": "Fade",
                    "transitionUuid": "00000000-0000-0000-0000-000000000000",
                    "transitionKind": "fade_transition",
                    "transitionFixed": false,
                    "transitionConfigurable": true
                }]
            })),
        ),
        ("GetCurrentSceneTransition", transition_reply()),
        (
            "GetReplayBufferStatus",
            Reply::Ok(json!({"outputActive": true})),
        ),
        (
            "GetLastReplayBufferReplay",
            Reply::Ok(json!({"savedReplayPath": "/tmp/replay.mp4"})),
        ),
        (
            "GetVirtualCamStatus",
            Reply::Ok(json!({"outputActive": false})),
        ),
    ]
}

#[tokio::test]
async fn seeking_checks_fresh_duration_before_sending_cursor() {
    let (client, server) = mock_client(vec![(
        "GetMediaInputStatus",
        json!({"mediaState":"OBS_MEDIA_STATE_PLAYING","mediaDuration":5000,"mediaCursor":0}),
    )])
    .await;
    let error = client
        .execute_control(&ControlAction::Source(SourceCommand::SeekMedia {
            input: "Clip".into(),
            position_ms: 5001,
        }))
        .await
        .unwrap_err();
    assert!(crate::presentation::error::user_message(&error).contains("outside current duration"));
    assert_eq!(server.finish().await.len(), 2);
}

#[tokio::test]
async fn text_edit_only_overlays_text_and_preserves_other_properties() {
    let (client, server) = mock_client(vec![
        ("GetInputSettings", json!({"inputKind":"text_ft2_source_v2", "inputSettings":{"text":"Old","color":123,"from_file":false}})),
        ("GetInputDefaultSettings", json!({"defaultInputSettings":{"from_file":false}})),
        ("SetInputSettings", json!({})),
    ]).await;
    client
        .execute_control(&ControlAction::Source(SourceCommand::SetText {
            input: "Caption".into(),
            text: "New".into(),
        }))
        .await
        .unwrap();
    let requests = server.finish().await;
    assert_eq!(
        *request_data(&requests[3]),
        json!({"inputName":"Caption","inputSettings":{"text":"New"},"overlay":true})
    );
}

#[tokio::test]
async fn file_backed_text_never_sends_write() {
    let (client, server) = mock_client(vec![
        (
            "GetInputSettings",
            json!({"inputKind":"text_ft2_source_v2", "inputSettings":{}}),
        ),
        (
            "GetInputDefaultSettings",
            json!({"defaultInputSettings":{"from_file":true}}),
        ),
    ])
    .await;
    assert!(client
        .execute_control(&ControlAction::Source(SourceCommand::SetText {
            input: "Caption".into(),
            text: "New".into()
        }))
        .await
        .is_err());
    assert_eq!(server.finish().await.len(), 3);
}

#[tokio::test]
async fn filter_enabled_action_retains_source_and_filter_identity() {
    let (client, server) = mock_client(vec![("SetSourceFilterEnabled", json!({}))]).await;
    client
        .execute_control(&ControlAction::Source(SourceCommand::SetFilterEnabled {
            input: "Mic".into(),
            filter: "Noise suppression".into(),
            enabled: false,
        }))
        .await
        .unwrap();
    let requests = server.finish().await;
    assert_eq!(
        *request_data(&requests[1]),
        json!({"sourceName":"Mic","filterName":"Noise suppression","filterEnabled":false})
    );
}

#[test]
fn thumbnails_fit_canvas_without_stretching_or_unbounded_decode() {
    assert_eq!(thumbnail_dimensions(1920, 1080), (384, 216));
    assert_eq!(thumbnail_dimensions(1080, 1920), (122, 216));
    assert_eq!(thumbnail_dimensions(4000, 1000), (384, 96));
    assert_eq!(thumbnail_dimensions(0, 0), (1, 1));
    assert_eq!(thumbnail_dimensions(320, 180), (320, 180));
}

#[tokio::test]
async fn cancelled_thumbnail_does_not_request_canvas_settings() {
    let (client, server) = mock_client(vec![]).await;
    assert!(client
        .get_scene_thumbnail("Portrait", &std::sync::atomic::AtomicBool::new(true))
        .await
        .is_err());
    assert_eq!(server.finish().await.len(), 1);
}

#[tokio::test]
async fn thumbnail_request_is_bounded_and_preserves_portrait_canvas() {
    let (client,server)=mock_client(vec![
        ("GetVideoSettings",json!({"fpsNumerator":30,"fpsDenominator":1,"baseWidth":1080,"baseHeight":1920,"outputWidth":1080,"outputHeight":1920})),
        ("GetSourceScreenshot", json!({"imageData": super::png_data_uri(122, 216).0})),
    ]).await;
    client
        .get_scene_thumbnail("Portrait", &std::sync::atomic::AtomicBool::new(false))
        .await
        .unwrap();
    let requests = server.finish().await;
    assert_eq!(
        *request_data(&requests[2]),
        json!({"sourceName":"Portrait","imageFormat":"png","imageWidth":122,"imageHeight":216,"imageCompressionQuality":-1})
    );
}

#[tokio::test]
async fn a_screenshot_that_is_not_a_bounded_png_is_refused() {
    let (client, server) = mock_client(vec![
        (
            "GetVideoSettings",
            json!({"fpsNumerator":30,"fpsDenominator":1,"baseWidth":1920,"baseHeight":1080,"outputWidth":1920,"outputHeight":1080}),
        ),
        (
            "GetSourceScreenshot",
            json!({"imageData":"data:image/png;base64,aGVsbG8="}),
        ),
    ])
    .await;
    let error = client
        .get_scene_thumbnail("Program", &std::sync::atomic::AtomicBool::new(false))
        .await
        .unwrap_err();
    assert!(error.to_string().contains("bounded PNG"), "{error}");
    server.finish().await;
}

#[tokio::test]
async fn fader_silence_unity_and_finite_levels_reach_wire_canonically() {
    let (client, server) = mock_client(vec![
        ("SetInputVolume", json!({})),
        ("SetInputVolume", json!({})),
        ("SetInputVolume", json!({})),
    ])
    .await;
    for db in [*FADER_RANGE.start(), *FADER_RANGE.end(), -6.0] {
        client
            .execute_control(&ControlAction::Audio(AudioCommand::Volume {
                input: "Mic".into(),
                db: VolumeDb::try_from(db).unwrap(),
            }))
            .await
            .unwrap();
    }
    let requests = server.finish().await;
    assert_eq!(request_data(&requests[1])["inputVolumeMul"], 0.0);
    assert_eq!(request_data(&requests[2])["inputVolumeMul"], 1.0);
    let finite = request_data(&requests[3])["inputVolumeMul"]
        .as_f64()
        .unwrap();
    let expected = f64::from(VolumeDb::clamped(-6.0).to_gain());
    assert!((finite - expected).abs() < 0.000001);
    assert_eq!(requests.len(), 4);
}

#[tokio::test]
async fn explicit_actions_send_identity_without_cached_names() {
    let uuid = "00000000-0000-0000-0000-000000000001";
    let (client, server) = mock_client(vec![
        ("SetInputMute", json!({})),
        ("TriggerMediaInputAction", json!({})),
        ("SetSourceFilterEnabled", json!({})),
        ("GetStudioModeEnabled", json!({"studioModeEnabled":true})),
        ("SetCurrentPreviewScene", json!({})),
    ])
    .await;
    for action in [
        ControlAction::Audio(AudioCommand::Mute {
            input: "Reused name".into(),
            muted: true,
        }),
        ControlAction::Source(SourceCommand::Media {
            input: "Reused name".into(),
            action: MediaAction::Restart,
        }),
        ControlAction::Source(SourceCommand::SetFilterEnabled {
            input: "Reused name".into(),
            filter: "Limiter".into(),
            enabled: true,
        }),
        ControlAction::Program(ProgramCommand::ActivateScene {
            scene: "Reused scene".into(),
            studio_enabled: true,
        }),
    ] {
        client
            .execute_control_with_identity_if(&action, Some(uuid), &|| true)
            .await
            .unwrap();
    }
    let requests = server.finish().await;
    for (index, key) in [
        (1, "inputUuid"),
        (2, "inputUuid"),
        (3, "sourceUuid"),
        (5, "sceneUuid"),
    ] {
        let data = request_data(&requests[index]);
        assert_eq!(data[key], uuid);
        for name in ["inputName", "sourceName", "sceneName"] {
            assert!(data.get(name).is_none());
        }
    }
}

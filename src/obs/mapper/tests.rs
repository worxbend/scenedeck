use obws::events::{Event, OutputState};
use obws::responses::recording::RecordStatus;
use obws::responses::streaming::StreamStatus;

use super::audio::{db_from_mul, map_input_levels};
use super::outputs::{map_output_state, map_output_status};
use super::{map_event, map_record_status, map_stream_health, map_stream_status};
use crate::domain::connection::capabilities::ObsCapability;
use crate::domain::kernel::identity::ObsUuid;
use crate::domain::outputs::output::{OutputRunState, OutputStatus};
use crate::domain::test_support::endpoint;
use crate::domain::test_support::meter::SILENT_CHANNEL;
use crate::obs::event::ObsEvent;

#[test]
fn text_allowlist_excludes_browser_and_arbitrary_plugins() {
    assert!(super::is_text_kind("text_ft2_source"));
    assert!(super::is_text_kind("text_gdiplus_v2"));
    assert!(!super::is_text_kind("browser_source"));
    assert!(!super::is_text_kind("my_text_plugin"));
}

#[test]
fn media_allowlist_holds_only_the_built_in_media_sources() {
    assert!(super::is_media_kind("ffmpeg_source"));
    assert!(super::is_media_kind("vlc_source"));
    assert!(!super::is_media_kind("browser_source"));
    assert!(!super::is_media_kind("text_ft2_source_v2"));
}

#[test]
fn a_seek_needs_a_positive_reported_duration_and_a_position_within_it() {
    let seek = |position_ms, duration_ms: Option<i64>| {
        super::map_media_cursor(position_ms, duration_ms.map(time::Duration::milliseconds))
            .map(|cursor| cursor.position_ms())
            .map_err(|error| crate::presentation::error::user_message(&error))
    };

    assert_eq!(seek(5_000, Some(5_000)), Ok(5_000));
    for duration_ms in [None, Some(0), Some(-5_000)] {
        let error = seek(0, duration_ms).unwrap_err();
        assert!(
            error.contains("duration unavailable"),
            "{duration_ms:?}: {error}"
        );
    }
    for position_ms in [-1, 5_001] {
        let error = seek(position_ms, Some(5_000)).unwrap_err();
        assert!(
            error.contains("outside current duration"),
            "{position_ms}: {error}"
        );
    }
}

#[test]
fn version_is_bound_to_the_connection_and_endpoint_that_asked() {
    let version = serde_json::from_value(crate::obs::testing::wire::version(&["png"])).unwrap();

    let info = super::map_version(&version, endpoint::loopback(4455).key(), "studio-b".into());

    assert_eq!(info.connection_id, "studio-b".into());
    assert_eq!(info.endpoint, "127.0.0.1:4455");
    assert_eq!(info.obs_version, "31.0.0");
    assert_eq!(info.websocket_version, "5.5.0");
    assert_eq!(info.supported_image_formats, ["png"]);
}

#[test]
fn version_carries_the_advertised_requests_as_capabilities() {
    let version = serde_json::from_value(serde_json::json!({
        "obsStudioVersion": "32.0.0",
        "obsWebSocketVersion": "5.6.0",
        "rpcVersion": 1,
        "availableRequests": ["GetVersion", "SetInputMute", "StartStream"],
        "supportedImageFormats": ["png"],
        "platform": "ubuntu",
        "platformDescription": "Ubuntu 24.04"
    }))
    .unwrap();
    let info = super::map_version(&version, endpoint::loopback(4455).key(), "studio-b".into());
    assert_eq!(
        info.capabilities,
        [ObsCapability::SetInputMute, ObsCapability::StartStream]
            .into_iter()
            .collect()
    );
}

#[test]
fn scene_inventory_keeps_uuid_and_treats_nil_as_unknown() {
    let wire = serde_json::from_value(serde_json::json!({"scenes": [
        {"sceneName": "Unknown", "sceneUuid": "00000000-0000-0000-0000-000000000000", "sceneIndex": 0},
        {"sceneName": "Camera", "sceneUuid": "00000000-0000-0000-0000-000000000001", "sceneIndex": 1}
    ]})).unwrap();
    let inventory = super::map_scenes(wire);
    assert_eq!(inventory.scenes[0].id, "Camera");
    assert_eq!(
        inventory.scenes[0].uuid.as_deref(),
        Some("00000000-0000-0000-0000-000000000001")
    );
    assert_eq!(inventory.scenes[1].uuid, None);
}

#[test]
fn scene_rename_event_keeps_both_names_for_curation_migration() {
    let event = serde_json::from_value(serde_json::json!({
        "eventType": "SceneNameChanged",
        "eventData": {
            "sceneUuid": "00000000-0000-0000-0000-000000000001",
            "oldSceneName": "Camera",
            "sceneName": "Guest"
        }
    }))
    .unwrap();
    assert_eq!(
        super::map_event(event),
        crate::obs::event::ObsEvent::SceneRenamed {
            uuid: ObsUuid::parse("00000000-0000-0000-0000-000000000001"),
            old: "Camera".into(),
            new: "Guest".into()
        }
    );
}

#[test]
fn every_obs_media_state_maps_to_a_domain_state() {
    use obws::responses::media_inputs::MediaState as ObsMediaState;

    use super::sources::map_media_state;
    use crate::domain::workspace::source::MediaState;
    for (wire, expected) in [
        ("OBS_MEDIA_STATE_NONE", MediaState::None),
        ("OBS_MEDIA_STATE_PLAYING", MediaState::Playing),
        ("OBS_MEDIA_STATE_OPENING", MediaState::Opening),
        ("OBS_MEDIA_STATE_BUFFERING", MediaState::Buffering),
        ("OBS_MEDIA_STATE_PAUSED", MediaState::Paused),
        ("OBS_MEDIA_STATE_STOPPED", MediaState::Stopped),
        ("OBS_MEDIA_STATE_ENDED", MediaState::Ended),
        ("OBS_MEDIA_STATE_ERROR", MediaState::Error),
        ("OBS_MEDIA_STATE_FUTURE", MediaState::Unknown),
    ] {
        let state: ObsMediaState = serde_json::from_value(serde_json::json!(wire)).unwrap();
        assert_eq!(map_media_state(state), expected, "{wire}");
    }
}

#[test]
fn value_events_do_not_invalidate_topology_or_scene_mode() {
    use crate::obs::event::ObsEvent;
    use serde_json::json;
    for (name, mut data, expected) in [
        (
            "SceneTransitionEnded",
            json!({"transitionName":"Fade"}),
            ObsEvent::Ignored,
        ),
        (
            "SceneItemEnableStateChanged",
            json!({"sceneName":"Main", "sceneItemId":1, "sceneItemEnabled":false}),
            ObsEvent::SceneItemVisibilityChanged,
        ),
        (
            "CurrentPreviewSceneChanged",
            json!({"sceneName":"Preview"}),
            ObsEvent::ControlsChanged,
        ),
        (
            "InputAudioBalanceChanged",
            json!({"inputName":"Mic", "inputAudioBalance":0.5}),
            ObsEvent::ControlsChanged,
        ),
        (
            "StudioModeStateChanged",
            json!({"studioModeEnabled":true}),
            ObsEvent::StudioModeChanged(true),
        ),
    ] {
        for field in ["sceneUuid", "transitionUuid", "inputUuid"] {
            data[field] = json!("00000000-0000-0000-0000-000000000001");
        }
        let event = serde_json::from_value(json!({"eventType":name, "eventData":data})).unwrap();
        assert_eq!(super::map_event(event), expected, "{name}");
    }
}

#[test]
fn paused_record_event_keeps_recording_active_for_resume_and_stop() {
    let event = super::map_event(obws::events::Event::RecordStateChanged {
        active: false,
        state: obws::events::OutputState::Paused,
        path: None,
    });
    let crate::obs::event::ObsEvent::RecordStatusUpdated(status) = event else {
        panic!("record status");
    };
    assert!(status.active);
    assert_eq!(
        status.state,
        crate::domain::outputs::output::OutputRunState::Paused
    );
}

#[test]
fn volume_meters_map_to_one_reading_per_input() {
    let event = Event::InputVolumeMeters {
        inputs: vec![obws::events::InputVolumeMeter {
            name: "Mic".to_string(),
            levels: vec![[0.5, 0.5, 0.5]],
        }],
    };

    let ObsEvent::InputLevelsUpdated(levels) = map_event(event) else {
        panic!("volume meters should map to a levels update");
    };
    assert_eq!(levels.len(), 1);
    assert_eq!(levels[0].input, "Mic");
    assert_eq!(levels[0].channels.len(), 1);
}

#[test]
fn malformed_transport_readings_remain_distinct_from_digital_silence() {
    assert!(map_input_levels("Mic".into(), &[[0.0; 3]]).valid);
    assert!(!map_input_levels("Mic".into(), &[]).valid);
    for value in [-1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        for column in 0..3 {
            let mut values = [0.0; 3];
            values[column] = value;
            assert!(!map_input_levels("Mic".into(), &[values]).valid);
        }
    }
}

#[test]
fn unity_is_zero_db_and_silence_is_negative_infinity() {
    assert!((f64::from(db_from_mul(1.0)) - 0.0).abs() < 1e-9);
    assert!((f64::from(db_from_mul(0.5)) - (-6.0206)).abs() < 1e-3);
    assert_eq!(f64::from(db_from_mul(0.0)), f64::NEG_INFINITY);
    assert_eq!(f64::from(db_from_mul(-1.0)), f64::NEG_INFINITY);
    assert_eq!(f64::from(db_from_mul(f32::NAN)), f64::NEG_INFINITY);
}

#[test]
fn channel_levels_keep_obs_channel_order() {
    let levels = map_input_levels(
        "Mic".into(),
        &[[1.0, 1.0, 1.0], [0.5, 0.5, 0.25], [0.0, 0.0, 0.0]],
    );

    assert_eq!(levels.channels.len(), 3);
    assert!((f64::from(levels.channels[0].peak_db) - 0.0).abs() < 1e-9);
    assert!((f64::from(levels.channels[1].magnitude_db) - (-6.0206)).abs() < 1e-3);
    assert!((f64::from(levels.channels[1].input_peak_db) - (-12.041)).abs() < 1e-3);
    assert_eq!(levels.channels[2], SILENT_CHANNEL);
}

#[test]
fn output_state_mapping_preserves_lifecycle_meaning() {
    assert_eq!(
        map_output_state(OutputState::Starting),
        OutputRunState::Starting
    );
    assert_eq!(
        map_output_state(OutputState::Started),
        OutputRunState::Active
    );
    assert_eq!(
        map_output_state(OutputState::Stopping),
        OutputRunState::Stopping
    );
    assert_eq!(
        map_output_state(OutputState::Stopped),
        OutputRunState::Inactive
    );
    assert_eq!(
        map_output_state(OutputState::Reconnecting),
        OutputRunState::Reconnecting
    );
    assert_eq!(
        map_output_state(OutputState::Paused),
        OutputRunState::Paused
    );
    assert_eq!(
        map_output_state(OutputState::Resumed),
        OutputRunState::Active
    );
    assert_eq!(
        map_output_state(OutputState::Unknown),
        OutputRunState::Unknown
    );
}

#[test]
fn output_status_mapping_keeps_active_flag_and_detail() {
    let status = map_output_status(
        true,
        OutputState::Reconnected,
        Some("/tmp/recording.mkv".to_string()),
    );

    assert!(status.active);
    assert_eq!(status.state, OutputRunState::Active);
    assert_eq!(status.detail.as_deref(), Some("/tmp/recording.mkv"));
}

#[test]
fn event_mapping_normalizes_output_status_events() {
    assert_eq!(
        map_event(Event::StreamStateChanged {
            active: true,
            state: OutputState::Started,
        }),
        ObsEvent::StreamStatusUpdated(OutputStatus::active())
    );

    assert_eq!(
        map_event(Event::RecordStateChanged {
            active: false,
            state: OutputState::Stopped,
            path: Some("/tmp/done.mkv".to_string()),
        }),
        ObsEvent::RecordStatusUpdated(OutputStatus::inactive().with_detail("/tmp/done.mkv"))
    );

    assert_eq!(
        map_event(Event::RecordFileChanged {
            path: "/tmp/live.mkv".to_string(),
        }),
        ObsEvent::RecordStatusUpdated(OutputStatus::active_with_detail("/tmp/live.mkv"))
    );
}

#[test]
fn stream_status_mapping_prioritizes_reconnecting() {
    let status = map_stream_status(StreamStatus {
        active: true,
        reconnecting: true,
        ..Default::default()
    });

    assert!(status.active);
    assert_eq!(status.state, OutputRunState::Reconnecting);
    assert_eq!(status.detail, None);
}

#[test]
fn stream_status_mapping_reports_active_and_inactive() {
    let active = map_stream_status(StreamStatus {
        active: true,
        ..Default::default()
    });
    let inactive = map_stream_status(StreamStatus::default());

    assert_eq!(active.state, OutputRunState::Active);
    assert_eq!(inactive.state, OutputRunState::Inactive);
}

#[test]
fn stream_health_mapping_carries_congestion_and_frame_counters() {
    let health = map_stream_health(StreamStatus {
        active: true,
        reconnecting: false,
        congestion: 0.5,
        bytes: 4_096,
        skipped_frames: 12,
        total_frames: 1_200,
        ..Default::default()
    });

    assert!(health.active);
    assert!(!health.reconnecting);
    assert!((health.congestion - 0.5).abs() < f64::EPSILON);
    assert_eq!(health.bytes, 4_096);
    assert_eq!(health.skipped_frames, 12);
    assert_eq!(health.total_frames, 1_200);
}

#[test]
fn stream_health_mapping_clamps_congestion_into_the_gauge_range() {
    let over = map_stream_health(StreamStatus {
        congestion: 3.5,
        ..Default::default()
    });
    let under = map_stream_health(StreamStatus {
        congestion: -1.0,
        ..Default::default()
    });

    assert_eq!(over.congestion, 1.0);
    assert_eq!(under.congestion, 0.0);
}

#[test]
fn record_status_mapping_prioritizes_paused() {
    let status = map_record_status(RecordStatus {
        active: true,
        paused: true,
        duration: time::Duration::milliseconds(12_345),
        ..Default::default()
    });

    assert!(status.active);
    assert_eq!(status.state, OutputRunState::Paused);
    assert_eq!(status.detail, None);
    assert_eq!(status.duration_ms, Some(12_345));
}

#[test]
fn every_monitor_setting_round_trips_through_the_protocol() {
    use crate::domain::audio::settings::AudioMonitoring;
    for monitor in [
        AudioMonitoring::Off,
        AudioMonitoring::MonitorOnly,
        AudioMonitoring::MonitorAndOutput,
    ] {
        let wire = super::to_obws_monitor_type(monitor);
        assert_eq!(super::map_monitor_type(wire), Some(monitor));
    }
}

#[test]
fn media_status_keeps_playback_and_millisecond_cursors() {
    use crate::domain::workspace::source::MediaState;
    let playing = obws::responses::media_inputs::MediaStatus {
        state: obws::responses::media_inputs::MediaState::Playing,
        duration: Some(time::Duration::milliseconds(5_000)),
        cursor: Some(time::Duration::milliseconds(1_250)),
    };
    let mapped = super::map_media_status(playing);
    assert_eq!(mapped.state, MediaState::Playing);
    assert_eq!(mapped.duration_ms, Some(5_000));
    assert_eq!(mapped.cursor_ms, Some(1_250));

    let idle = obws::responses::media_inputs::MediaStatus {
        state: obws::responses::media_inputs::MediaState::None,
        duration: None,
        cursor: None,
    };
    let mapped = super::map_media_status(idle);
    assert_eq!(mapped.duration_ms, None);
    assert_eq!(mapped.cursor_ms, None);
}

#[test]
fn profile_and_collection_lists_keep_obs_order_and_the_current_name() {
    let profiles = super::map_profiles(obws::responses::profiles::Profiles {
        current: "Show".into(),
        profiles: vec!["Edit".into(), "Show".into()],
    });
    assert_eq!(profiles.items, ["Edit", "Show"]);
    assert_eq!(profiles.current.as_deref(), Some("Show"));

    let collections =
        super::map_scene_collections(obws::responses::scene_collections::SceneCollections {
            current: "Guest".into(),
            collections: vec!["Main".into(), "Guest".into()],
        });
    assert_eq!(collections.items, ["Main", "Guest"]);
    assert_eq!(collections.current.as_deref(), Some("Guest"));
}

#[test]
fn transition_names_stay_in_the_order_obs_listed() {
    let list = serde_json::from_value(serde_json::json!({
        "transitions": [
            {
                "transitionName": "Fade",
                "transitionUuid": "00000000-0000-0000-0000-000000000000",
                "transitionKind": "fade_transition",
                "transitionFixed": false,
                "transitionConfigurable": true
            },
            {
                "transitionName": "Cut",
                "transitionUuid": "00000000-0000-0000-0000-000000000001",
                "transitionKind": "cut_transition",
                "transitionFixed": true,
                "transitionConfigurable": false
            }
        ]
    }))
    .unwrap();
    assert_eq!(super::map_transitions(list), ["Fade", "Cut"]);
}

#[test]
fn record_status_mapping_reports_active_and_inactive() {
    let active = map_record_status(RecordStatus {
        active: true,
        ..Default::default()
    });
    let inactive = map_record_status(RecordStatus::default());

    assert_eq!(active.state, OutputRunState::Active);
    assert_eq!(inactive.state, OutputRunState::Inactive);
    assert_eq!(inactive.duration_ms, None);
    assert_eq!(
        map_record_status(RecordStatus {
            active: true,
            duration: time::Duration::milliseconds(-1),
            ..Default::default()
        })
        .duration_ms,
        None
    );
}

#[test]
fn current_transition_offers_a_duration_only_when_it_is_adjustable() {
    let transition = |fixed: bool, duration: Option<i64>| {
        let current = serde_json::from_value(serde_json::json!({
            "transitionName": "Fade",
            "transitionUuid": "00000000-0000-0000-0000-000000000001",
            "transitionKind": "fade_transition",
            "transitionFixed": fixed,
            "transitionDuration": duration,
            "transitionConfigurable": true,
            "transitionSettings": null,
        }))
        .unwrap();
        super::map_current_transition(current)
    };
    let duration_ms = |fixed, duration| transition(fixed, duration).duration.map(i64::from);

    assert_eq!(transition(false, Some(300)).name, "Fade");
    assert_eq!(duration_ms(false, Some(300)), Some(300));
    assert_eq!(duration_ms(true, Some(300)), None);
    assert_eq!(duration_ms(false, None), None);
    assert_eq!(duration_ms(false, Some(0)), Some(50));
    assert_eq!(duration_ms(false, Some(60_000)), Some(20_000));
}

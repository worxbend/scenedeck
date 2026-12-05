//! Maps obws response types to our domain types.
//!
//! All OBS-specific types stop here.  Nothing above this module imports from `obws`.

use obws::events::{Event, OutputState};
use obws::responses::general::{Stats, Version};
use obws::responses::media_inputs::MediaState as ObsMediaState;
use obws::responses::recording::RecordStatus;
use obws::responses::scenes::Scenes;
use obws::responses::streaming::StreamStatus;

use crate::domain::audio::gain::LinearGain;
use crate::domain::audio::meter::{ChannelLevel, InputLevels};
use crate::domain::connection::id::ConnectionId;
use crate::domain::connection::server_info::ConnectionInfo;
use crate::domain::diagnostics::observation::{ObsStats, StreamHealth};
use crate::domain::kernel::identity::InputName;
use crate::domain::outputs::output::{OutputRunState, OutputStatus};
use crate::domain::program::scene::{Scene, SceneInventory};
use crate::domain::workspace::source::MediaState;
use crate::obs::event::ObsEvent;

mod capabilities;

#[cfg(test)]
mod event_tests;

/// Convert OBS version metadata into domain connection info.
pub(super) fn map_version(v: &Version) -> ConnectionInfo {
    ConnectionInfo {
        connection_id: ConnectionId::legacy_default(),
        endpoint: String::new(),
        obs_version: v.obs_studio_version.to_string(),
        websocket_version: v.obs_web_socket_version.to_string(),
        capabilities: capabilities::map_capabilities(&v.available_requests),
        supported_image_formats: v.supported_image_formats.clone(),
    }
}

/// Convert the `GetSceneList` response into a domain `SceneInventory`.
///
/// OBS returns scenes in reverse order (highest index = first in the UI switcher),
/// so we reverse the list here to match the user's scene switcher order.
pub(super) fn map_scenes(resp: Scenes) -> SceneInventory {
    let current_id = resp.current_program_scene.map(|s| s.name.into());

    let scenes = resp
        .scenes
        .iter()
        .rev()
        .map(|s| Scene {
            uuid: (!s.id.uuid.is_nil()).then(|| s.id.uuid.to_string()),
            id: s.id.name.as_str().into(),
        })
        .collect();

    SceneInventory {
        scenes,
        current_id,
        previous_id: None,
    }
}

/// Convert an OBS output lifecycle state into the app's normalized state.
fn map_output_state(state: OutputState) -> OutputRunState {
    match state {
        OutputState::Starting => OutputRunState::Starting,
        OutputState::Started => OutputRunState::Active,
        OutputState::Stopping => OutputRunState::Stopping,
        OutputState::Stopped => OutputRunState::Inactive,
        OutputState::Reconnecting => OutputRunState::Reconnecting,
        OutputState::Reconnected => OutputRunState::Active,
        OutputState::Paused => OutputRunState::Paused,
        OutputState::Resumed => OutputRunState::Active,
        OutputState::Unknown => OutputRunState::Unknown,
        _ => OutputRunState::Unknown,
    }
}

/// Convert an OBS output event payload into a domain output status.
fn map_output_status(active: bool, state: OutputState, detail: Option<String>) -> OutputStatus {
    OutputStatus::new(active, map_output_state(state)).with_optional_detail(detail)
}

/// Convert `GetStreamStatus` into the app's normalized output status.
pub(super) fn map_stream_status(status: StreamStatus) -> OutputStatus {
    OutputStatus::new(
        status.active,
        if status.reconnecting {
            OutputRunState::Reconnecting
        } else if status.active {
            OutputRunState::Active
        } else {
            OutputRunState::Inactive
        },
    )
}

/// Convert `GetStreamStatus` into the app's stream health snapshot.
///
/// OBS reports congestion as an `f32` in `0.0..=1.0`; it is widened here and
/// clamped so a malformed reading cannot skew a gauge.
pub(super) fn map_stream_health(status: StreamStatus) -> StreamHealth {
    StreamHealth {
        active: status.active,
        reconnecting: status.reconnecting,
        congestion: f64::from(status.congestion).clamp(0.0, 1.0),
        skipped_frames: status.skipped_frames,
        total_frames: status.total_frames,
        bytes: status.bytes,
    }
}

/// Read the configured video target without deriving it from jittery measurements.
pub(super) fn configured_fps(settings: &obws::responses::config::VideoSettings) -> Option<f64> {
    (settings.fps_numerator > 0 && settings.fps_denominator > 0)
        .then(|| f64::from(settings.fps_numerator) / f64::from(settings.fps_denominator))
}

/// Convert `GetStats` into the app's normalized OBS performance snapshot.
pub(super) fn map_stats(stats: Stats) -> ObsStats {
    ObsStats {
        disk_space_mb: (stats.available_disk_space.is_finite()
            && stats.available_disk_space >= 0.0)
            .then_some(stats.available_disk_space),
        cpu_usage_percent: stats.cpu_usage,
        memory_usage_mb: stats.memory_usage,
        active_fps: stats.active_fps,
        configured_fps: None,
        average_frame_render_time_ms: stats.average_frame_render_time,
        render_skipped_frames: stats.render_skipped_frames,
        render_total_frames: stats.render_total_frames,
        output_skipped_frames: stats.output_skipped_frames,
        output_total_frames: stats.output_total_frames,
    }
}

/// Convert `GetRecordStatus` into the app's normalized output status.
pub(super) fn map_record_status(status: RecordStatus) -> OutputStatus {
    let duration_ms = status
        .active
        .then(|| u64::try_from(status.duration.whole_milliseconds()).ok())
        .flatten();
    let mut output = OutputStatus::new(
        status.active,
        if status.paused {
            OutputRunState::Paused
        } else if status.active {
            OutputRunState::Active
        } else {
            OutputRunState::Inactive
        },
    );
    output.duration_ms = duration_ms;
    output
}

/// Convert a raw OBS event into the controller-facing event model.
pub(super) fn map_event(event: Event) -> ObsEvent {
    match event {
        Event::StreamStateChanged { active, state } => {
            ObsEvent::StreamStatusUpdated(map_output_status(active, state, None))
        }
        Event::RecordStateChanged {
            active,
            state,
            path,
        } => ObsEvent::RecordStatusUpdated(map_output_status(
            // OBS reports outputActive=false while paused. The recording still
            // exists and must keep Resume/Stop available.
            active || matches!(state, OutputState::Paused | OutputState::Resumed),
            state,
            path,
        )),
        Event::RecordFileChanged { path } => {
            ObsEvent::RecordStatusUpdated(OutputStatus::active_with_detail(path))
        }
        Event::CurrentProgramSceneChanged { id } => {
            ObsEvent::CurrentProgramSceneChanged(id.name.into())
        }
        Event::InputMuteStateChanged { id, muted } => ObsEvent::InputMuteChanged {
            input: id.name.into(),
            muted,
        },
        Event::InputVolumeChanged { id, mul, db } => ObsEvent::InputVolumeChanged {
            input: id.name.into(),
            volume_mul: mul,
            volume_db: db,
        },
        Event::InputVolumeMeters { inputs } => ObsEvent::InputLevelsUpdated(
            inputs
                .iter()
                .map(|input| map_input_levels(input.name.as_str().into(), &input.levels))
                .collect(),
        ),
        Event::InputCreated { .. }
        | Event::InputRemoved { .. }
        | Event::InputNameChanged { .. } => ObsEvent::InputsChanged,
        Event::SceneItemCreated { .. }
        | Event::SceneItemRemoved { .. }
        | Event::SceneItemListReindexed { .. } => ObsEvent::SceneItemsChanged,
        Event::SceneItemEnableStateChanged { .. } => ObsEvent::SceneItemVisibilityChanged,
        Event::CurrentProfileChanged { name } => ObsEvent::CurrentProfileChanged(name),
        Event::ProfileListChanged { profiles } => ObsEvent::ProfileListChanged(profiles),
        Event::CurrentSceneCollectionChanged { name } => {
            ObsEvent::CurrentSceneCollectionChanged(name)
        }
        Event::SceneCollectionListChanged { collections } => {
            ObsEvent::SceneCollectionListChanged(collections)
        }
        Event::SceneListChanged { .. } => ObsEvent::SceneListChanged,
        Event::SceneNameChanged {
            uuid,
            old_name,
            new_name,
        } => ObsEvent::SceneRenamed {
            uuid: (!uuid.is_nil()).then(|| uuid.to_string()),
            old: old_name.into(),
            new: new_name.into(),
        },
        Event::ReplayBufferSaved { path } => {
            ObsEvent::ReplaySaved(path.to_string_lossy().into_owned())
        }
        Event::CurrentSceneCollectionChanging { .. } => ObsEvent::CollectionChanging,
        Event::StudioModeStateChanged { enabled } => ObsEvent::StudioModeChanged(enabled),
        Event::VirtualcamStateChanged { active, state } => {
            let status = map_output_status(active, state, None);
            ObsEvent::VirtualCameraChanged((!status.state.is_transitioning()).then_some(active))
        }
        // Program/Preview events already publish the resulting scene. Ended is
        // the transition cut point, not a mode or topology change.
        Event::SceneTransitionEnded { .. } => ObsEvent::Ignored,
        Event::ReplayBufferStateChanged { .. }
        | Event::CurrentPreviewSceneChanged { .. }
        | Event::CurrentSceneTransitionChanged { .. }
        | Event::CurrentSceneTransitionDurationChanged { .. }
        | Event::SourceFilterCreated { .. }
        | Event::SourceFilterRemoved { .. }
        | Event::SourceFilterEnableStateChanged { .. }
        | Event::SourceFilterNameChanged { .. }
        | Event::SourceFilterSettingsChanged { .. }
        | Event::SourceFilterListReindexed { .. }
        | Event::InputSettingsChanged { .. }
        | Event::InputAudioBalanceChanged { .. }
        | Event::InputAudioSyncOffsetChanged { .. }
        | Event::InputAudioTracksChanged { .. }
        | Event::InputAudioMonitorTypeChanged { .. }
        | Event::MediaInputPlaybackStarted { .. }
        | Event::MediaInputPlaybackEnded { .. }
        | Event::MediaInputActionTriggered { .. } => ObsEvent::ControlsChanged,
        _ => ObsEvent::Ignored,
    }
}

/// Convert one input's volume-meter channels to a decibel reading.
///
/// A reading with no channels, or with any negative or non-finite multiplier,
/// is kept but marked invalid, so it stays distinct from digital silence.
fn map_input_levels(input: InputName, levels: &[[f32; 3]]) -> InputLevels {
    InputLevels {
        input,
        valid: !levels.is_empty()
            && levels
                .iter()
                .flatten()
                .all(|value| value.is_finite() && *value >= 0.0),
        channels: levels.iter().copied().map(map_channel_level).collect(),
    }
}

/// Convert OBS's `[magnitude, peak, inputPeak]` multipliers to decibels.
fn map_channel_level([magnitude, peak, input_peak]: [f32; 3]) -> ChannelLevel {
    ChannelLevel {
        magnitude_db: db_from_mul(magnitude),
        peak_db: db_from_mul(peak),
        input_peak_db: db_from_mul(input_peak),
    }
}

/// Convert OBS's single-precision level multiplier to decibels.
///
/// Zero, negative, and non-finite multipliers all mean "no signal" and map to
/// negative infinity rather than to a huge negative number, so callers can test
/// for silence without picking an arbitrary threshold.
fn db_from_mul(mul: f32) -> f64 {
    LinearGain::new(f64::from(mul)).to_db().into()
}

pub(crate) fn map_media_state(state: ObsMediaState) -> MediaState {
    match state {
        ObsMediaState::None => MediaState::None,
        ObsMediaState::Playing => MediaState::Playing,
        ObsMediaState::Opening => MediaState::Opening,
        ObsMediaState::Buffering => MediaState::Buffering,
        ObsMediaState::Paused => MediaState::Paused,
        ObsMediaState::Stopped => MediaState::Stopped,
        ObsMediaState::Ended => MediaState::Ended,
        ObsMediaState::Error => MediaState::Error,
        _ => MediaState::Unknown,
    }
}

/// Only OBS's built-in text sources have a defined text-editing contract.
pub(super) fn is_text_kind(kind: &str) -> bool {
    matches!(
        kind,
        "text_ft2_source"
            | "text_ft2_source_v2"
            | "text_gdiplus"
            | "text_gdiplus_v2"
            | "text_gdiplus_v3"
    )
}

#[cfg(test)]
mod tests {
    use crate::domain::connection::capabilities::ObsCapability;

    #[test]
    fn text_allowlist_excludes_browser_and_arbitrary_plugins() {
        assert!(super::is_text_kind("text_ft2_source"));
        assert!(super::is_text_kind("text_gdiplus_v2"));
        assert!(!super::is_text_kind("browser_source"));
        assert!(!super::is_text_kind("my_text_plugin"));
    }

    #[test]
    fn version_carries_the_advertised_requests_as_capabilities() {
        let wire = serde_json::from_value(serde_json::json!({
            "obsStudioVersion": "32.0.0",
            "obsWebSocketVersion": "5.6.0",
            "rpcVersion": 1,
            "availableRequests": ["GetVersion", "SetInputMute", "StartStream"],
            "supportedImageFormats": ["png"],
            "platform": "ubuntu",
            "platformDescription": "Ubuntu 24.04"
        }))
        .unwrap();
        let info = super::map_version(&wire);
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
                uuid: Some("00000000-0000-0000-0000-000000000001".into()),
                old: "Camera".into(),
                new: "Guest".into()
            }
        );
    }

    #[test]
    fn every_obs_media_state_maps_to_a_domain_state() {
        use super::{map_media_state, MediaState, ObsMediaState};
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
            let event =
                serde_json::from_value(json!({"eventType":name, "eventData":data})).unwrap();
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
    use super::*;
    use crate::domain::test_support::meter::SILENT_CHANNEL;
    use obws::events::OutputState;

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
        assert!((db_from_mul(1.0) - 0.0).abs() < 1e-9);
        assert!((db_from_mul(0.5) - (-6.0206)).abs() < 1e-3);
        assert_eq!(db_from_mul(0.0), f64::NEG_INFINITY);
        assert_eq!(db_from_mul(-1.0), f64::NEG_INFINITY);
        assert_eq!(db_from_mul(f32::NAN), f64::NEG_INFINITY);
    }

    #[test]
    fn channel_levels_keep_obs_channel_order() {
        let levels = map_input_levels(
            "Mic".into(),
            &[[1.0, 1.0, 1.0], [0.5, 0.5, 0.25], [0.0, 0.0, 0.0]],
        );

        assert_eq!(levels.channels.len(), 3);
        assert!((levels.channels[0].peak_db - 0.0).abs() < 1e-9);
        assert!((levels.channels[1].magnitude_db - (-6.0206)).abs() < 1e-3);
        assert!((levels.channels[1].input_peak_db - (-12.041)).abs() < 1e-3);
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
}

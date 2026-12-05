//! Maps obws response types to our domain types.
//!
//! All OBS-specific types stop here.  Nothing above this module imports from `obws`.

use obws::events::{Event, OutputState};
use obws::responses::filters::SourceFilter as ObsSourceFilter;
use obws::responses::general::{Stats, Version};
use obws::responses::media_inputs::MediaState as ObsMediaState;
use obws::responses::recording::RecordStatus;
use obws::responses::scenes::Scenes;
use obws::responses::streaming::StreamStatus;
use obws::responses::transitions::CurrentSceneTransition;

use crate::domain::audio::gain::{Decibels, LinearGain};
use crate::domain::audio::meter::{ChannelLevel, InputLevels};
use crate::domain::connection::endpoint::EndpointKey;
use crate::domain::connection::id::ConnectionId;
use crate::domain::connection::server_info::ConnectionInfo;
use crate::domain::diagnostics::observation::{ObsStats, StreamHealth};
use crate::domain::kernel::identity::{InputName, ObsUuid};
use crate::domain::outputs::output::{OutputRunState, OutputStatus};
use crate::domain::program::scene::{Scene, SceneInventory};
use crate::domain::program::studio::{CurrentTransition, TransitionDuration};
use crate::domain::workspace::command::{MediaCursor, SeekRefusal};
use crate::domain::workspace::source::{FilterName, MediaState, SourceFilter};
use crate::infra::error::ObsRequestError;
use crate::obs::error::refused;
use crate::obs::event::ObsEvent;

mod capabilities;

#[cfg(test)]
mod event_tests;
#[cfg(test)]
mod tests;

/// Convert OBS version metadata into the connection info of the session
/// that asked `endpoint` for it on behalf of `connection_id`.
pub(super) fn map_version(
    v: &Version,
    endpoint: EndpointKey,
    connection_id: ConnectionId,
) -> ConnectionInfo {
    ConnectionInfo {
        connection_id,
        endpoint: endpoint.into(),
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
            uuid: ObsUuid::parse(s.id.uuid.to_string()),
            id: s.id.name.as_str().into(),
        })
        .collect();

    SceneInventory {
        scenes,
        current_id,
        previous_id: None,
    }
}

/// Convert the `GetCurrentSceneTransition` response. A fixed transition has
/// no duration to edit, and a duration outside the range SceneDeck can set
/// reads as the nearest one it can.
pub(super) fn map_current_transition(transition: CurrentSceneTransition) -> CurrentTransition {
    let duration = transition
        .duration
        .filter(|_| !transition.fixed)
        .and_then(|duration| i64::try_from(duration.whole_milliseconds()).ok())
        .map(TransitionDuration::clamped);
    CurrentTransition {
        name: transition.id.name.into(),
        duration,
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
        free_disk_mib: (stats.available_disk_space.is_finite()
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
            uuid: ObsUuid::parse(uuid.to_string()),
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
fn db_from_mul(mul: f32) -> Decibels {
    LinearGain::new(f64::from(mul)).to_db()
}

pub(crate) fn map_source_filter(filter: ObsSourceFilter) -> SourceFilter {
    SourceFilter {
        name: FilterName::from(filter.name),
        kind: filter.kind,
        enabled: filter.enabled,
    }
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

/// Where a seek to `position_ms` lands on media whose duration OBS reports
/// now. A negative duration is no duration.
pub(super) fn map_media_cursor(
    position_ms: i64,
    duration: Option<time::Duration>,
) -> Result<MediaCursor, crate::infra::error::AppError> {
    let duration = duration.and_then(|duration| std::time::Duration::try_from(duration).ok());
    MediaCursor::within(position_ms, duration).map_err(|refusal| {
        refused(match refusal {
            SeekRefusal::DurationUnknown => ObsRequestError::SEEK_DURATION,
            SeekRefusal::OutsideDuration => ObsRequestError::SEEK_OUTSIDE,
        })
    })
}

/// OBS's built-in media sources, the only kinds whose playback SceneDeck
/// reads and controls.
pub(super) fn is_media_kind(kind: &str) -> bool {
    matches!(kind, "ffmpeg_source" | "vlc_source")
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

//! Filters, media playback, and the text and media kind allowlists.

use obws::responses::filters::SourceFilter as ObsSourceFilter;
use obws::responses::media_inputs::MediaState as ObsMediaState;

use crate::domain::workspace::command::{MediaCursor, SeekRefusal};
use crate::domain::workspace::source::{FilterName, MediaState, SourceFilter};
use crate::infra::error::ObsRequestError;
use crate::obs::error::refused;

pub(in crate::obs) fn map_source_filter(filter: ObsSourceFilter) -> SourceFilter {
    SourceFilter {
        name: FilterName::from(filter.name),
        kind: filter.kind,
        enabled: filter.enabled,
    }
}

pub(in crate::obs) fn map_media_state(state: ObsMediaState) -> MediaState {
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
pub(in crate::obs) fn map_media_cursor(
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
pub(in crate::obs) fn is_media_kind(kind: &str) -> bool {
    matches!(kind, "ffmpeg_source" | "vlc_source")
}

/// Only OBS's built-in text sources have a defined text-editing contract.
pub(in crate::obs) fn is_text_kind(kind: &str) -> bool {
    matches!(
        kind,
        "text_ft2_source"
            | "text_ft2_source_v2"
            | "text_gdiplus"
            | "text_gdiplus_v2"
            | "text_gdiplus_v3"
    )
}

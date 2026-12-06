//! Stream and record status, and the output lifecycle on an event.

use obws::events::OutputState;
use obws::responses::recording::RecordStatus;
use obws::responses::streaming::StreamStatus;

use crate::domain::outputs::output::{OutputRunState, OutputStatus};

/// Convert an OBS output lifecycle state into the app's normalized state.
pub(super) fn map_output_state(state: OutputState) -> OutputRunState {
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
pub(super) fn map_output_status(
    active: bool,
    state: OutputState,
    detail: Option<String>,
) -> OutputStatus {
    OutputStatus::new(active, map_output_state(state)).with_optional_detail(detail)
}

/// Convert `GetStreamStatus` into the app's normalized output status.
pub(in crate::obs) fn map_stream_status(status: StreamStatus) -> OutputStatus {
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

/// Convert `GetRecordStatus` into the app's normalized output status.
pub(in crate::obs) fn map_record_status(status: RecordStatus) -> OutputStatus {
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

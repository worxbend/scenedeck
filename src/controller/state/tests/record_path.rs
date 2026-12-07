//! A recording file split updates the path and leaves the run in place.

use std::time::Duration;

use super::fixtures::app_state;
use crate::controller::event::AppEvent;
use crate::domain::outputs::output::{OutputKind, OutputRunState, OutputStatus};
use crate::infra::clock::Now;

#[test]
fn record_file_change_keeps_pause_duration_and_active_clock() {
    let mut state = app_state();
    let start = Now::fixture(1_000);
    state.apply_output_event(
        &AppEvent::OutputStatusUpdated(
            OutputKind::Record,
            OutputStatus {
                active: true,
                state: OutputRunState::Paused,
                detail: Some("/rec/part-1.mkv".into()),
                duration_ms: Some(42_000),
                path_only: false,
            },
            start.instant,
        ),
        start,
    );
    let since = state.record_active_since;
    state.apply_output_event(
        &AppEvent::OutputStatusUpdated(
            OutputKind::Record,
            OutputStatus::path_update("/rec/part-2.mkv"),
            start.instant + Duration::from_secs(1),
        ),
        Now::fixture(1_001),
    );

    assert!(state.record_status.active);
    assert_eq!(state.record_status.state, OutputRunState::Paused);
    assert_eq!(state.record_status.duration_ms, Some(42_000));
    assert_eq!(
        state.record_status.detail.as_deref(),
        Some("/rec/part-2.mkv")
    );
    assert_eq!(
        state.last_recording_path.as_deref(),
        Some("/rec/part-2.mkv")
    );
    assert_eq!(state.record_active_since, since);
    assert!(since.is_some());
}

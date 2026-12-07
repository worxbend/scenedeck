use super::*;
use crate::controller::test_support::state::app_state;
use crate::domain::outputs::output::{OutputRunState, OutputStatus};
use std::time::Instant;

#[test]
fn a_failed_output_status_read_leaves_the_live_output() {
    let mut state = app_state();
    state.set_stream_status(OutputStatus::new(true, OutputRunState::Active));
    state.set_record_status(OutputStatus::new(true, OutputRunState::Active));
    state.workspace.dirty = false;
    let mut event = completion(&state);
    assert!(event.result.is_ok());
    let Ok(read) = event.result.as_mut() else {
        return;
    };
    let now = Instant::now();
    read.stream_status = Err("stream unread".into());
    read.record_status = Err("record unread".into());
    read.stream_observed_at = now;
    read.record_observed_at = now;
    assert!(complete_workspace(&mut state, event, Now::fixture(0)));
    assert_eq!(state.stream_status.state, OutputRunState::Active);
    assert_eq!(state.record_status.state, OutputRunState::Active);
    assert!(state.stream_status.active && state.record_status.active);
}

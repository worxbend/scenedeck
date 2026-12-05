use super::*;
#[test]
fn observation_before_ack_is_preserved_without_false_request_correlation() {
    let mut results = OutputResults::default();
    let request = results.request(
        OutputResultKind::ReplaySave,
        ProductionScope::default(),
        Now::fixture(1),
    );
    let observed = results.observe(
        OutputResultKind::ReplaySave,
        ProductionScope::default(),
        Some("/obs/replay.mkv".into()),
        2,
    );
    results.acknowledge(request, 3);
    let entries: Vec<_> = results.entries().collect();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].status, OutputResultStatus::Acknowledged);
    assert_eq!(entries[1].id, observed);
    assert_eq!(entries[1].status, OutputResultStatus::Observed);
    assert_eq!(entries[1].path.as_deref(), Some("/obs/replay.mkv"));
}
#[test]
fn external_observations_and_same_paths_remain_independent_evidence() {
    let mut results = OutputResults::default();
    for time in 1..=2 {
        results.observe(
            OutputResultKind::ReplaySave,
            ProductionScope::default(),
            Some("same.mkv".into()),
            time,
        );
    }
    assert_eq!(results.entries().count(), 2);
}
#[test]
fn timeout_and_scope_loss_never_invent_saved_results() {
    let mut results = OutputResults::default();
    let first = results.request(
        OutputResultKind::ReplaySave,
        ProductionScope::default(),
        Now::fixture(10),
    );
    results.acknowledge(first, 20);
    results.expire(Now::fixture(30_010));
    let second = results.request(
        OutputResultKind::RecordingChapter,
        ProductionScope::default(),
        Now::fixture(30_011),
    );
    results.invalidate(30_012);
    results.acknowledge(second, 30_013);
    assert!(results
        .entries()
        .all(|entry| entry.status == OutputResultStatus::Unconfirmed && entry.path.is_none()));
}
#[test]
fn failed_request_retains_error_and_history_is_bounded() {
    let mut results = OutputResults::default();
    let id = results.request(
        OutputResultKind::RecordingSplit,
        ProductionScope::default(),
        Now::fixture(1),
    );
    results.fail(id, "Unsupported format".into(), 2);
    assert_eq!(
        results.entries().next().unwrap().detail.as_deref(),
        Some("Unsupported format")
    );
    for time in 3..100 {
        results.observe(
            OutputResultKind::RecordingStop,
            ProductionScope::default(),
            None,
            time,
        );
    }
    assert_eq!(results.entries().count(), LIMIT);
}

fn status_of(results: &OutputResults, id: u64) -> OutputResultStatus {
    results
        .entries()
        .find(|entry| entry.id == id)
        .map(|entry| entry.status)
        .expect("result is retained")
}

#[test]
fn confirmation_expires_on_monotonic_time_when_the_wall_clock_steps_back() {
    let requested = Now::fixture(3_600_000);
    let mut results = OutputResults::default();
    let id = results.request(
        OutputResultKind::ReplaySave,
        ProductionScope::default(),
        requested,
    );
    results.acknowledge(id, requested.unix_ms);
    let stepped_back = Now {
        instant: requested.instant + CONFIRMATION_TIMEOUT,
        unix_ms: 0,
    };

    assert!(results.expire(stepped_back));

    let entry = results.entries().next().expect("result is retained");
    assert_eq!(entry.status, OutputResultStatus::Unconfirmed);
    assert_eq!(entry.updated_unix_ms, 0);
}

#[test]
fn confirmation_stays_pending_when_the_wall_clock_jumps_forward() {
    let requested = Now::fixture(0);
    let mut results = OutputResults::default();
    let id = results.request(
        OutputResultKind::RecordingChapter,
        ProductionScope::default(),
        requested,
    );
    let jumped_forward = Now {
        instant: requested.instant + Duration::from_secs(1),
        unix_ms: 60 * 60 * 1000,
    };

    assert!(!results.expire(jumped_forward));

    assert_eq!(status_of(&results, id), OutputResultStatus::Requested);
}

#[test]
fn confirmation_deadline_is_exactly_the_timeout_after_the_request() {
    let requested = Now::fixture(0);
    let mut results = OutputResults::default();
    let id = results.request(
        OutputResultKind::RecordingSplit,
        ProductionScope::default(),
        requested,
    );
    let just_before = Now {
        instant: requested.instant + CONFIRMATION_TIMEOUT - Duration::from_millis(1),
        unix_ms: requested.unix_ms,
    };
    let at_deadline = Now {
        instant: requested.instant + CONFIRMATION_TIMEOUT,
        unix_ms: requested.unix_ms,
    };

    assert!(!results.expire(just_before));
    assert_eq!(status_of(&results, id), OutputResultStatus::Requested);
    assert!(results.expire(at_deadline));
    assert_eq!(status_of(&results, id), OutputResultStatus::Unconfirmed);
}

#[test]
fn only_requested_and_acknowledged_results_are_pending() {
    let pending: Vec<_> = OutputResultStatus::ALL
        .into_iter()
        .filter(|status| status.is_pending())
        .collect();

    assert_eq!(
        pending,
        [
            OutputResultStatus::Requested,
            OutputResultStatus::Acknowledged
        ]
    );
}

#[test]
fn pending_lookup_finds_unsettled_requests_only() {
    let mut results = OutputResults::default();
    let requested = results.request(
        OutputResultKind::ReplaySave,
        ProductionScope::default(),
        Now::fixture(1),
    );
    let acknowledged = results.request(
        OutputResultKind::RecordingStop,
        ProductionScope::default(),
        Now::fixture(2),
    );
    results.acknowledge(acknowledged, 3);
    let failed = results.request(
        OutputResultKind::RecordingSplit,
        ProductionScope::default(),
        Now::fixture(4),
    );
    results.fail(failed, "Unsupported format".into(), 5);
    let observed = results.observe(
        OutputResultKind::ReplaySave,
        ProductionScope::default(),
        None,
        6,
    );

    assert_eq!(
        results.pending_mut(requested).map(|result| result.id),
        Some(requested)
    );
    assert_eq!(
        results.pending_mut(acknowledged).map(|result| result.id),
        Some(acknowledged)
    );
    assert!(results.pending_mut(failed).is_none());
    assert!(results.pending_mut(observed).is_none());
    assert!(results.pending_mut(observed + 1).is_none());
}

#[test]
fn settled_results_ignore_late_acknowledgements_and_failures() {
    let mut results = OutputResults::default();
    let id = results.request(
        OutputResultKind::RecordingChapter,
        ProductionScope::default(),
        Now::fixture(1),
    );
    results.fail(id, "first".into(), 2);
    results.acknowledge(id, 3);
    results.fail(id, "second".into(), 4);

    let entry = results.entries().next().expect("result is retained");
    assert_eq!(entry.status, OutputResultStatus::Failed);
    assert_eq!(entry.detail.as_deref(), Some("first"));
    assert_eq!(entry.updated_unix_ms, 2);
}

#[test]
fn invalidation_marks_every_pending_request_unconfirmed_at_that_time() {
    let mut results = OutputResults::default();
    let requested = results.request(
        OutputResultKind::ReplaySave,
        ProductionScope::default(),
        Now::fixture(1),
    );
    let acknowledged = results.request(
        OutputResultKind::RecordingStop,
        ProductionScope::default(),
        Now::fixture(2),
    );
    results.acknowledge(acknowledged, 3);
    let observed = results.observe(
        OutputResultKind::ReplaySave,
        ProductionScope::default(),
        None,
        4,
    );

    results.invalidate(9);

    for id in [requested, acknowledged] {
        let entry = results
            .entries()
            .find(|entry| entry.id == id)
            .expect("result is retained");
        assert_eq!(entry.status, OutputResultStatus::Unconfirmed);
        assert_eq!(entry.updated_unix_ms, 9);
    }
    assert_eq!(status_of(&results, observed), OutputResultStatus::Observed);
}

#[test]
fn observed_results_never_expire() {
    let observed_at = Now::fixture(0);
    let mut results = OutputResults::default();
    let id = results.observe(
        OutputResultKind::ReplaySave,
        ProductionScope::default(),
        Some("replay.mkv".into()),
        observed_at.unix_ms,
    );
    let much_later = Now {
        instant: observed_at.instant + CONFIRMATION_TIMEOUT * 10,
        unix_ms: observed_at.unix_ms,
    };

    assert!(!results.expire(much_later));

    assert_eq!(status_of(&results, id), OutputResultStatus::Observed);
}

use super::*;
use crate::domain::{
    diagnostics::health::{Activity, HealthMonitor},
    outputs::output::OutputRunState,
};
#[test]
fn only_unrequested_connection_loss_latches_and_retry_does_not_hide_it() {
    let mut health = HealthMonitor::default();
    health.disconnected();
    assert!(health.alerts(Instant::now()).is_empty());
    health.connected();
    health.connection_requested();
    health.disconnected();
    assert!(health.alerts(Instant::now()).is_empty());
    health.connected();
    health.disconnected();
    let alert = health.alerts(Instant::now())[0].clone();
    assert_eq!(alert.kind, AlertKind::Output(OutputAlert::ConnectionLost));
    health.connection_requested();
    health.disconnected();
    assert_eq!(health.alerts(Instant::now()), std::slice::from_ref(&alert));
    health.connected();
    assert!(health.alerts(Instant::now()).is_empty());
    health.disconnected();
    health.acknowledge(alert);
    assert_eq!(
        health.alerts(Instant::now()).len(),
        1,
        "old acknowledgement cannot dismiss new loss"
    );
    health.acknowledge(health.alerts(Instant::now())[0].clone());
    assert!(health.alerts(Instant::now()).is_empty());
}
#[test]
fn unexpected_stop_needs_observed_active_then_inactive_and_is_not_repeated() {
    let now = Instant::now();
    let mut health = HealthMonitor::default();
    health.connected();
    for kind in [OutputKind::Stream, OutputKind::Record] {
        health.observe_output(kind, &OutputStatus::inactive(), now);
        assert!(health.alerts(now).is_empty());
        health.observe_output(kind, &OutputStatus::active(), now);
        health.observe_output(
            kind,
            &OutputStatus::new(false, OutputRunState::Unknown),
            now,
        );
        assert!(health.alerts(now).is_empty());
        health.observe_output(kind, &OutputStatus::inactive(), now);
        let alert = health.alerts(now)[0].clone();
        assert_eq!(alert.kind, AlertKind::Output(stopped(kind)));
        health.observe_output(kind, &OutputStatus::inactive(), now);
        assert_eq!(health.alerts(now), std::slice::from_ref(&alert));
        health.acknowledge(alert);
        health.observe_output(kind, &OutputStatus::inactive(), now);
        assert!(health.alerts(now).is_empty());
    }
}
#[test]
fn admitted_stop_is_expected_but_failures_and_expired_intent_are_not_completion() {
    let now = Instant::now();
    let mut health = HealthMonitor::default();
    health.connected();
    let pending = OutputStatus::new(true, OutputRunState::Stopping);
    for kind in [OutputKind::Stream, OutputKind::Record] {
        health.observe_output(kind, &OutputStatus::active(), now);
        health.output_pending(kind, &pending, now);
        assert!(health.alerts(now).is_empty());
        health.observe_output(
            kind,
            &OutputStatus::inactive(),
            now + Duration::from_secs(1),
        );
        assert!(health.alerts(now).is_empty());
        health.observe_output(kind, &OutputStatus::active(), now);
        health.output_pending(kind, &pending, now);
        health.output_failed(kind, false);
        assert!(
            health.alerts(now).is_empty(),
            "failure/fallback alone is not observed termination"
        );
        health.observe_output(
            kind,
            &OutputStatus::inactive(),
            now + Duration::from_secs(1),
        );
        assert_eq!(health.alerts(now)[0].kind, AlertKind::Output(stopped(kind)));
        health.observe_output(kind, &OutputStatus::active(), now);
        assert!(health.alerts(now).is_empty());
        health.output_pending(kind, &pending, now);
        health.observe_output(
            kind,
            &OutputStatus::inactive(),
            now + Duration::from_secs(31),
        );
        assert_eq!(health.alerts(now)[0].kind, AlertKind::Output(stopped(kind)));
        health.observe_output(kind, &OutputStatus::active(), now);
    }
}
#[test]
fn losing_connection_keeps_already_observed_stop_incidents_until_new_session() {
    let now = Instant::now();
    let mut health = HealthMonitor::default();
    health.connected();
    health.observe_output(OutputKind::Record, &OutputStatus::active(), now);
    health.observe_output(OutputKind::Record, &OutputStatus::inactive(), now);
    health.disconnected();
    assert_eq!(
        health
            .alerts(now)
            .iter()
            .map(|alert| alert.kind.clone())
            .collect::<Vec<_>>(),
        [
            AlertKind::Output(OutputAlert::ConnectionLost),
            AlertKind::Output(OutputAlert::RecordStopped),
        ]
    );
    health.connected();
    assert!(health.alerts(now).is_empty());
}

#[test]
fn session_retirement_cannot_invent_stops_or_carry_intent_into_a_new_session() {
    let now = Instant::now();
    let mut health = HealthMonitor::default();
    health.connected();
    health.observe_output(OutputKind::Record, &OutputStatus::active(), now);
    health.output_pending(
        OutputKind::Record,
        &OutputStatus::new(true, OutputRunState::Stopping),
        now,
    );
    health.output_failed(OutputKind::Record, true);
    health.disconnected();
    health.observe_output(OutputKind::Record, &OutputStatus::inactive(), now);
    assert_eq!(
        health
            .alerts(now)
            .iter()
            .map(|alert| alert.kind.clone())
            .collect::<Vec<_>>(),
        [AlertKind::Output(OutputAlert::ConnectionLost)]
    );
    health.connected();
    health.observe_output(OutputKind::Record, &OutputStatus::inactive(), now);
    assert!(health.alerts(now).is_empty());
    health.observe_output(OutputKind::Record, &OutputStatus::active(), now);
    health.observe_output(OutputKind::Record, &OutputStatus::inactive(), now);
    assert_eq!(
        health.alerts(now)[0].kind,
        AlertKind::Output(OutputAlert::RecordStopped)
    );
}

#[test]
fn output_activity_follows_an_agreeing_status_and_stays_unknown_otherwise() {
    assert_eq!(Activity::of(&OutputStatus::inactive()), Activity::Idle);
    assert_eq!(Activity::of(&OutputStatus::active()), Activity::Active);
    for state in [
        OutputRunState::Paused,
        OutputRunState::Stopping,
        OutputRunState::Reconnecting,
    ] {
        assert_eq!(
            Activity::of(&OutputStatus::new(true, state)),
            Activity::Active
        );
        assert_eq!(
            Activity::of(&OutputStatus::new(false, state)),
            Activity::Unknown
        );
    }
    assert_eq!(
        Activity::of(&OutputStatus::new(true, OutputRunState::Starting)),
        Activity::Unknown
    );
    assert_eq!(
        Activity::of(&OutputStatus::new(true, OutputRunState::Inactive)),
        Activity::Unknown
    );
    assert_eq!(
        Activity::of(&OutputStatus::new(false, OutputRunState::Unknown)),
        Activity::Unknown
    );
}

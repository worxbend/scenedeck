//! Connection and output incidents retain evidence until recovery or acknowledgement.
use super::{Alert, AlertKind, AlertPhase};
use crate::domain::{
    kernel::observation::fresh_within,
    outputs::{
        output::{OutputKind, OutputRunState, OutputStatus},
        per_output::PerOutput,
    },
    revision::Generation,
};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};
const STOP_INTENT_LIMIT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Default)]
pub(super) struct OutputWatch {
    seen_active: bool,
    observed_active: Option<bool>,
    expected_stop: Option<Instant>,
}
impl OutputWatch {
    fn observe(&mut self, status: &OutputStatus, at: Instant) -> bool {
        use OutputRunState::*;
        self.observed_active = match status.state {
            Inactive if !status.active => Some(false),
            Active | Paused | Stopping | Reconnecting if status.active => Some(true),
            _ => None,
        };
        if self.observed_active == Some(true) {
            self.seen_active = true;
        } else if self.observed_active == Some(false) {
            let expected = self
                .expected_stop
                .is_some_and(|intent| fresh_within(intent, at, STOP_INTENT_LIMIT));
            let unexpected = self.seen_active && !expected;
            self.seen_active = false;
            self.expected_stop = None;
            return unexpected;
        }
        false
    }
}
fn stopped(kind: OutputKind) -> AlertKind {
    match kind {
        OutputKind::Stream => AlertKind::StreamStopped,
        OutputKind::Record => AlertKind::RecordStopped,
    }
}

/// Connection loss and unexpected output stops, latched until recovery or
/// acknowledgement. Each latch gets a new event id, so a stale acknowledgement
/// cannot dismiss a newer incident of the same kind.
#[derive(Debug, Clone, Default)]
pub(super) struct OutputAlerts {
    was_connected: bool,
    expected_disconnect: bool,
    watches: PerOutput<OutputWatch>,
    next_event: Generation,
    events: BTreeMap<AlertKind, u64>,
}

impl OutputAlerts {
    fn latch(&mut self, kind: AlertKind) {
        if !self.events.contains_key(&kind) {
            self.next_event.advance();
            self.events.insert(kind, self.next_event.get());
        }
    }
    pub(super) fn connection_requested(&mut self) {
        self.expected_disconnect = true;
    }
    pub(super) fn connected(&mut self) {
        self.events.clear();
        self.watches = Default::default();
        self.was_connected = true;
        self.expected_disconnect = false;
    }
    pub(super) fn disconnected(&mut self) {
        self.watches = Default::default();
        if self.was_connected && !self.expected_disconnect {
            self.latch(AlertKind::ConnectionLost);
        }
        self.was_connected = false;
        self.expected_disconnect = false;
    }
    pub(super) fn pending(&mut self, kind: OutputKind, status: &OutputStatus, at: Instant) {
        if !self.was_connected {
            return;
        }
        self.watches.get_mut(kind).expected_stop =
            (status.state == OutputRunState::Stopping).then_some(at);
    }
    pub(super) fn failed(&mut self, kind: OutputKind, uncertain: bool) {
        if !uncertain {
            self.watches.get_mut(kind).expected_stop = None;
        } else {
            self.unobserved(kind);
        }
    }
    pub(super) fn activity(&self, kind: OutputKind) -> Option<bool> {
        self.watches.get(kind).observed_active
    }
    /// Whether the output has been seen running since it last stopped.
    pub(super) fn seen_active(&self, kind: OutputKind) -> bool {
        self.watches.get(kind).seen_active
    }
    pub(super) fn unobserved(&mut self, kind: OutputKind) {
        self.watches.get_mut(kind).observed_active = None;
    }
    pub(super) fn observe(&mut self, kind: OutputKind, status: &OutputStatus, at: Instant) {
        if !self.was_connected {
            return;
        }
        let watch = self.watches.get_mut(kind);
        let unexpected = watch.observe(status, at);
        if watch.observed_active == Some(true) {
            self.events.remove(&stopped(kind));
        }
        if unexpected {
            self.latch(stopped(kind));
        }
    }
    pub(super) fn acknowledge(&mut self, alert: Alert) {
        if alert.event_id.is_some() && self.events.get(&alert.kind).copied() == alert.event_id {
            self.events.remove(&alert.kind);
        }
    }
    pub(super) fn alerts(&self) -> impl Iterator<Item = Alert> + '_ {
        self.events.iter().map(|(kind, id)| Alert {
            kind: *kind,
            phase: AlertPhase::Active,
            event_id: Some(*id),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::diagnostics::health::HealthMonitor;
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
        let alert = health.alerts(Instant::now())[0];
        assert_eq!(alert.kind, AlertKind::ConnectionLost);
        health.connection_requested();
        health.disconnected();
        assert_eq!(health.alerts(Instant::now()), [alert]);
        health.connected();
        assert!(health.alerts(Instant::now()).is_empty());
        health.disconnected();
        health.acknowledge(alert);
        assert_eq!(
            health.alerts(Instant::now()).len(),
            1,
            "old acknowledgement cannot dismiss new loss"
        );
        health.acknowledge(health.alerts(Instant::now())[0]);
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
            let alert = health.alerts(now)[0];
            assert_eq!(alert.kind, stopped(kind));
            health.observe_output(kind, &OutputStatus::inactive(), now);
            assert_eq!(health.alerts(now), [alert]);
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
            assert_eq!(health.alerts(now)[0].kind, stopped(kind));
            health.observe_output(kind, &OutputStatus::active(), now);
            assert!(health.alerts(now).is_empty());
            health.output_pending(kind, &pending, now);
            health.observe_output(
                kind,
                &OutputStatus::inactive(),
                now + Duration::from_secs(31),
            );
            assert_eq!(health.alerts(now)[0].kind, stopped(kind));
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
                .map(|alert| alert.kind)
                .collect::<Vec<_>>(),
            [AlertKind::ConnectionLost, AlertKind::RecordStopped]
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
                .map(|alert| alert.kind)
                .collect::<Vec<_>>(),
            [AlertKind::ConnectionLost]
        );
        health.connected();
        health.observe_output(OutputKind::Record, &OutputStatus::inactive(), now);
        assert!(health.alerts(now).is_empty());
        health.observe_output(OutputKind::Record, &OutputStatus::active(), now);
        health.observe_output(OutputKind::Record, &OutputStatus::inactive(), now);
        assert_eq!(health.alerts(now)[0].kind, AlertKind::RecordStopped);
    }
}

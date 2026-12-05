//! Connection and output incidents retain evidence until recovery or acknowledgement.
use super::{Activity, Alert, AlertKind, AlertPhase, OutputAlert};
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
    activity: Activity,
    expected_stop: Option<Instant>,
}
impl OutputWatch {
    fn observe(&mut self, status: &OutputStatus, at: Instant) -> bool {
        self.activity = Activity::of(status);
        if self.activity.is_active() {
            self.seen_active = true;
        } else if self.activity.is_idle() {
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
fn stopped(kind: OutputKind) -> OutputAlert {
    match kind {
        OutputKind::Stream => OutputAlert::StreamStopped,
        OutputKind::Record => OutputAlert::RecordStopped,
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
    events: BTreeMap<OutputAlert, u64>,
}

impl OutputAlerts {
    fn latch(&mut self, kind: OutputAlert) {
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
            self.latch(OutputAlert::ConnectionLost);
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
    pub(super) fn activity(&self, kind: OutputKind) -> Activity {
        self.watches.get(kind).activity
    }
    /// Whether the output has been seen running since it last stopped.
    pub(super) fn seen_active(&self, kind: OutputKind) -> bool {
        self.watches.get(kind).seen_active
    }
    pub(super) fn unobserved(&mut self, kind: OutputKind) {
        self.watches.get_mut(kind).activity = Activity::Unknown;
    }
    pub(super) fn observe(&mut self, kind: OutputKind, status: &OutputStatus, at: Instant) {
        if !self.was_connected {
            return;
        }
        let watch = self.watches.get_mut(kind);
        let unexpected = watch.observe(status, at);
        if watch.activity.is_active() {
            self.events.remove(&stopped(kind));
        }
        if unexpected {
            self.latch(stopped(kind));
        }
    }
    pub(super) fn acknowledge(&mut self, alert: Alert) {
        let AlertKind::Output(kind) = alert.kind else {
            return;
        };
        if alert.event_id.is_some() && self.events.get(&kind).copied() == alert.event_id {
            self.events.remove(&kind);
        }
    }
    pub(super) fn alerts(&self) -> impl Iterator<Item = Alert> + '_ {
        self.events.iter().map(|(kind, id)| Alert {
            kind: AlertKind::Output(*kind),
            phase: AlertPhase::Active,
            event_id: Some(*id),
        })
    }
}

#[cfg(test)]
mod tests;

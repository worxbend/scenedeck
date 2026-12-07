//! One condition's hysteresis: raise after a sustained bad interval, clear after a cooldown.
use super::AlertPhase;
use crate::domain::{
    diagnostics::observation::STATS_SAMPLE_MAX_AGE, kernel::observation::fresh_within,
};
use std::time::{Duration, Instant};

const RAISE_AFTER: Duration = Duration::from_secs(5);
/// Recovery cooldown: brief healthy intervals do not repeatedly clear/recreate an incident.
const CLEAR_AFTER: Duration = Duration::from_secs(10);

/// Where one sampled condition sits. Illegal combinations of "raised" and
/// "waiting to clear" cannot be represented.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SustainedState {
    Idle,
    Raising { since: Instant },
    Raised { since: Instant },
    Clearing { since: Instant },
}

#[derive(Debug, Clone)]
pub(super) struct Sustained {
    max_gap: Duration,
    raise_after: Duration,
    last: Option<Instant>,
    condition: Option<bool>,
    state: SustainedState,
}
impl Default for Sustained {
    fn default() -> Self {
        Self::new(STATS_SAMPLE_MAX_AGE, RAISE_AFTER)
    }
}
impl Sustained {
    pub(super) fn new(max_gap: Duration, raise_after: Duration) -> Self {
        Self {
            max_gap,
            raise_after,
            last: None,
            condition: None,
            state: SustainedState::Idle,
        }
    }
    pub(super) fn unavailable(&mut self) {
        self.condition = None;
        self.note_unknown();
    }
    pub(super) fn observe(&mut self, condition: Option<bool>, at: Instant) {
        if self.last.is_some_and(|last| at <= last) {
            return;
        }
        let gapped = self
            .last
            .is_some_and(|last| at.duration_since(last) > self.max_gap);
        self.last = Some(at);
        self.condition = condition;
        if gapped {
            self.drop_open_window(at);
        }
        match condition {
            Some(true) => self.note_breach(at),
            Some(false) => self.note_healthy(at),
            None => self.note_unknown(),
        }
    }
    pub(super) fn phase(&self, now: Instant) -> Option<AlertPhase> {
        match self.state {
            SustainedState::Idle | SustainedState::Raising { .. } => None,
            SustainedState::Raised { since: _ } | SustainedState::Clearing { .. } => {
                Some(self.visible(now))
            }
        }
    }
    /// Receipt time plus the freshness gap, while this condition is still fresh.
    ///
    /// Past that instant the phase is unobserved and stays there until a new observation.
    pub(super) fn phase_boundary(&self, now: Instant) -> Option<Instant> {
        match self.state {
            SustainedState::Idle | SustainedState::Raising { .. } => None,
            SustainedState::Raised { .. } | SustainedState::Clearing { .. } => {
                let last = self.last?;
                let until = last.checked_add(self.max_gap)?;
                (self.condition.is_some() && fresh_within(last, now, self.max_gap)).then_some(until)
            }
        }
    }
    fn drop_open_window(&mut self, at: Instant) {
        self.state = match self.state {
            SustainedState::Raising { .. } => SustainedState::Idle,
            SustainedState::Clearing { .. } => SustainedState::Raised { since: at },
            state => state,
        };
    }
    fn note_breach(&mut self, at: Instant) {
        match self.state {
            SustainedState::Idle => self.state = SustainedState::Raising { since: at },
            SustainedState::Raising { since } => {
                if at.duration_since(since) >= self.raise_after {
                    self.state = SustainedState::Raised { since: at };
                }
            }
            SustainedState::Raised { .. } => {}
            SustainedState::Clearing { .. } => self.state = SustainedState::Raised { since: at },
        }
    }
    fn note_healthy(&mut self, at: Instant) {
        match self.state {
            SustainedState::Idle | SustainedState::Raising { .. } => {
                self.state = SustainedState::Idle;
            }
            SustainedState::Raised { .. } => self.state = SustainedState::Clearing { since: at },
            SustainedState::Clearing { since } => {
                if at.duration_since(since) >= CLEAR_AFTER {
                    self.state = SustainedState::Idle;
                }
            }
        }
    }
    fn note_unknown(&mut self) {
        match self.state {
            SustainedState::Idle | SustainedState::Raising { .. } => {
                self.state = SustainedState::Idle;
            }
            SustainedState::Raised { .. } => {}
            SustainedState::Clearing { .. } => self.stop_clearing(),
        }
    }
    /// Ends the clear window. The incident stays raised. Without a receipt,
    /// the mark is the time the clear started.
    fn stop_clearing(&mut self) {
        let SustainedState::Clearing { since } = self.state else {
            return;
        };
        self.state = SustainedState::Raised {
            since: self.last.unwrap_or(since),
        };
    }
    fn visible(&self, now: Instant) -> AlertPhase {
        if self.condition.is_none()
            || self
                .last
                .is_none_or(|at| !fresh_within(at, now, self.max_gap))
        {
            AlertPhase::Unobserved
        } else if self.condition == Some(false) {
            AlertPhase::Recovering
        } else {
            AlertPhase::Active
        }
    }
}

pub(super) fn earlier(left: Option<Instant>, right: Option<Instant>) -> Option<Instant> {
    match (left, right) {
        (Some(left), Some(right)) => Some(left.min(right)),
        (left, right) => left.or(right),
    }
}

#[cfg(test)]
mod tests;

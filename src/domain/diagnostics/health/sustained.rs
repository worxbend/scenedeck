//! One condition's hysteresis: raise after a sustained bad interval, clear after a cooldown.
use super::AlertPhase;
use crate::domain::{
    diagnostics::observation::STATS_SAMPLE_MAX_AGE, kernel::observation::fresh_within,
};
use std::time::{Duration, Instant};

const RAISE_AFTER: Duration = Duration::from_secs(5);
/// Recovery cooldown: brief healthy intervals do not repeatedly clear/recreate an incident.
const CLEAR_AFTER: Duration = Duration::from_secs(10);

#[derive(Debug, Clone)]
pub(super) struct Sustained {
    max_gap: Duration,
    raise_after: Duration,
    last: Option<Instant>,
    condition: Option<bool>,
    pending_since: Option<Instant>,
    clear_since: Option<Instant>,
    raised: bool,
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
            pending_since: None,
            clear_since: None,
            raised: false,
        }
    }
    pub(super) fn unavailable(&mut self) {
        self.condition = None;
        self.pending_since = None;
        self.clear_since = None;
    }
    pub(super) fn observe(&mut self, condition: Option<bool>, at: Instant) {
        if self.last.is_some_and(|last| at <= last) {
            return;
        }
        if self
            .last
            .is_some_and(|last| at.duration_since(last) > self.max_gap)
        {
            self.pending_since = None;
            self.clear_since = None;
        }
        self.last = Some(at);
        self.condition = condition;
        match condition {
            Some(true) => {
                self.clear_since = None;
                let since = *self.pending_since.get_or_insert(at);
                if at.duration_since(since) >= self.raise_after {
                    self.raised = true;
                }
            }
            Some(false) => {
                self.pending_since = None;
                if self.raised {
                    let since = *self.clear_since.get_or_insert(at);
                    if at.duration_since(since) >= CLEAR_AFTER {
                        self.raised = false;
                        self.clear_since = None;
                    }
                }
            }
            None => {
                self.pending_since = None;
                self.clear_since = None;
            }
        }
    }
    pub(super) fn phase(&self, now: Instant) -> Option<AlertPhase> {
        if !self.raised {
            return None;
        }
        Some(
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
            },
        )
    }
}

#[cfg(test)]
mod tests;

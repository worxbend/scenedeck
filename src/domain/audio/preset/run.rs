//! A reviewed intent and factual per-input results, independent of the editor.
use super::*;
use crate::domain::audio::gain::LinearGain;
use crate::domain::kernel::{observation::fresh_within, scope::ProductionScope};
use crate::domain::revision::Generation;
use std::time::{Duration, Instant};

/// How long a reviewed plan may still dispatch changes to OBS.
pub(crate) const PRESET_REVIEW_WINDOW: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PlannedInput {
    pub(crate) desired: PresetInput,
    pub(crate) before: Option<PresetInput>,
}

#[derive(Debug, Clone)]
pub(crate) struct PresetPlan {
    pub(crate) id: Generation,
    pub(crate) epoch: Generation,
    pub(crate) scope: ProductionScope,
    pub(crate) name: String,
    pub(crate) reviewed: Instant,
    pub(crate) inputs: Vec<PlannedInput>,
}
impl PresetPlan {
    /// Whether the plan may still dispatch at `now`, given its review time.
    pub(crate) fn is_fresh(&self, now: Instant) -> bool {
        fresh_within(self.reviewed, now, PRESET_REVIEW_WINDOW)
    }

    /// Well formed, bound to a scene collection and still fresh at `now`.
    pub(crate) fn valid(&self, now: Instant) -> bool {
        let targets: Vec<&InputRef> = self.inputs.iter().map(|row| &row.desired.target).collect();
        NAME_POLICY.admit(&self.name).is_some()
            && self.scope.has_collection()
            && self.is_fresh(now)
            && valid_targets(&targets)
            && self.inputs.iter().all(|row| {
                row.before.as_ref().is_none_or(|before| {
                    row.desired
                        .target
                        .matches(&before.target.name, before.target.uuid.as_deref())
                })
            })
    }
}
impl PresetInput {
    /// Gains compare at OBS precision, including values imported as f64.
    pub(crate) fn same_values(&self, other: &Self) -> bool {
        let gain = |input: &Self| LinearGain::new(f64::from(input.gain));
        self.target
            .matches(&other.target.name, other.target.uuid.as_deref())
            && self.muted == other.muted
            && gain(self).matches_at_obs_precision(gain(other))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PresetProperty {
    Gain,
    Mute,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum PresetPhase {
    #[default]
    Pending,
    Running,
    Observed,
    Unchanged,
    Missing,
    Changed,
    Failed,
    Unconfirmed,
    Cancelled,
}
impl PresetPhase {
    pub(crate) fn done(self) -> bool {
        !matches!(self, Self::Pending | Self::Running)
    }
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct PresetOutcome {
    pub(crate) phase: PresetPhase,
    pub(crate) gain_ack: bool,
    pub(crate) mute_ack: bool,
    pub(crate) observed: Option<PresetInput>,
    pub(crate) detail: Option<String>,
}
#[derive(Debug, Clone)]
pub(crate) struct PresetRun {
    pub(crate) plan: PresetPlan,
    pub(crate) outcomes: Vec<PresetOutcome>,
}
impl PresetRun {
    pub(crate) fn active(&self) -> bool {
        self.outcomes.iter().any(|row| !row.phase.done())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reviewed_at(reviewed: Instant) -> PresetPlan {
        PresetPlan {
            id: Generation::default(),
            epoch: Generation::default(),
            scope: ProductionScope::default(),
            name: String::new(),
            reviewed,
            inputs: Vec::new(),
        }
    }

    #[test]
    fn a_plan_dispatches_through_its_review_window_and_never_before_its_review() {
        let reviewed = Instant::now();
        let plan = reviewed_at(reviewed);
        assert!(plan.is_fresh(reviewed));
        assert!(plan.is_fresh(reviewed + PRESET_REVIEW_WINDOW));
        assert!(!plan.is_fresh(reviewed + PRESET_REVIEW_WINDOW + Duration::from_nanos(1)));
        assert!(!reviewed_at(reviewed + Duration::from_millis(1)).is_fresh(reviewed));
    }
}

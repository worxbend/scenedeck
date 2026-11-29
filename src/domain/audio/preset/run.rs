//! A reviewed intent and factual per-input results, independent of the editor.
use super::*;
use crate::domain::audio::gain::LinearGain;
use crate::domain::kernel::scope::ScopeBinding;
use std::time::{Duration, Instant};

/// How long a reviewed plan may still dispatch changes to OBS.
pub(crate) const PRESET_REVIEW_WINDOW: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PlannedInput {
    pub desired: PresetInput,
    pub before: Option<PresetInput>,
}

#[derive(Debug, Clone)]
pub(crate) struct PresetPlan {
    pub id: u64,
    pub epoch: u64,
    pub scope: ScopeBinding,
    pub name: String,
    pub reviewed: Instant,
    pub inputs: Vec<PlannedInput>,
}
impl PresetPlan {
    /// Whether the plan may still dispatch at `now`, given its review time.
    pub fn is_fresh(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.reviewed) <= PRESET_REVIEW_WINDOW
    }

    /// Well formed, bound to a scene collection and still fresh at `now`.
    pub fn valid(&self, now: Instant) -> bool {
        let targets: Vec<&ActionTarget> =
            self.inputs.iter().map(|row| &row.desired.target).collect();
        NAME_POLICY.admit(&self.name).is_some()
            && !self.scope.collection.is_empty()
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
    pub fn same_values(&self, other: &Self) -> bool {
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
    pub fn done(self) -> bool {
        !matches!(self, Self::Pending | Self::Running)
    }
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct PresetOutcome {
    pub phase: PresetPhase,
    pub gain_ack: bool,
    pub mute_ack: bool,
    pub observed: Option<PresetInput>,
    pub detail: Option<String>,
}
#[derive(Debug, Clone)]
pub(crate) struct PresetRun {
    pub plan: PresetPlan,
    pub outcomes: Vec<PresetOutcome>,
}
impl PresetRun {
    pub fn active(&self) -> bool {
        self.outcomes.iter().any(|row| !row.phase.done())
    }
}

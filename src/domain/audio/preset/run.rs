//! A reviewed intent and factual per-input results, independent of the editor.

use super::{valid_targets, InputRef, PresetInput, NAME_POLICY};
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

/// The operator's draft. It is not runnable until [`PresetPlan::review`].
#[derive(Debug, Clone)]
pub(crate) struct PresetPlan {
    id: Generation,
    epoch: Generation,
    scope: ProductionScope,
    name: String,
    reviewed: Instant,
    inputs: Vec<PlannedInput>,
}

/// A plan whose name, collection and inputs parsed against one observation.
#[derive(Debug, Clone)]
pub(crate) struct ReviewedPlan {
    plan: PresetPlan,
}

impl From<ReviewedPlan> for PresetPlan {
    fn from(plan: ReviewedPlan) -> Self {
        plan.plan
    }
}

/// The one input in `inputs` that `target` names, or `None` when it is missing
/// or ambiguous.
pub(crate) fn matching_input<'a>(
    inputs: &'a [PresetInput],
    target: &InputRef,
) -> Option<&'a PresetInput> {
    let mut matches = inputs
        .iter()
        .filter(|input| target.matches(&input.target.name, input.target.uuid.as_deref()));
    let input = matches.next()?;
    matches.next().is_none().then_some(input)
}

impl PresetPlan {
    pub(crate) fn draft(
        id: Generation,
        epoch: Generation,
        name: impl Into<String>,
        scope: ProductionScope,
        reviewed: Instant,
        inputs: Vec<PlannedInput>,
    ) -> Self {
        Self {
            id,
            epoch,
            scope,
            name: name.into(),
            reviewed,
            inputs,
        }
    }

    /// Parses this draft against the inputs observed at review.
    ///
    /// The name, the collection, the input limits and each recorded "before"
    /// are checked here, once. Freshness is not: the review window moves, so
    /// the caller passes the clock to [`Self::is_fresh`].
    pub(crate) fn review(&self, inputs: &[PresetInput]) -> Option<ReviewedPlan> {
        (self.admissible() && self.matches_inputs(inputs))
            .then(|| ReviewedPlan { plan: self.clone() })
    }

    /// The name, collection and input limits still parse, and `now` is inside
    /// the review window. Values against a fresh observation are [`Self::review`].
    pub(crate) fn holds(&self, now: Instant) -> bool {
        self.admissible() && self.is_fresh(now)
    }

    /// Whether the plan may still dispatch at `now`, given its review time.
    pub(crate) fn is_fresh(&self, now: Instant) -> bool {
        fresh_within(self.reviewed, now, PRESET_REVIEW_WINDOW)
    }

    pub(crate) fn id(&self) -> Generation {
        self.id
    }

    pub(crate) fn epoch(&self) -> Generation {
        self.epoch
    }

    pub(crate) fn scope(&self) -> &ProductionScope {
        &self.scope
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn inputs(&self) -> &[PlannedInput] {
        &self.inputs
    }

    /// The "before" values captured when the operator reviewed the plan.
    pub(crate) fn recorded(&self) -> Vec<PresetInput> {
        self.inputs
            .iter()
            .filter_map(|row| row.before.clone())
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn set_epoch(&mut self, epoch: Generation) {
        self.epoch = epoch;
    }

    #[cfg(test)]
    pub(crate) fn inputs_mut(&mut self) -> &mut Vec<PlannedInput> {
        &mut self.inputs
    }

    fn admissible(&self) -> bool {
        let targets: Vec<&InputRef> = self.inputs.iter().map(|row| &row.desired.target).collect();
        NAME_POLICY.admit(&self.name).is_some()
            && self.scope.has_collection()
            && valid_targets(&targets).is_ok()
            && self.inputs.iter().all(|row| {
                row.before.as_ref().is_none_or(|before| {
                    row.desired
                        .target
                        .matches(&before.target.name, before.target.uuid.as_deref())
                })
            })
    }

    fn matches_inputs(&self, inputs: &[PresetInput]) -> bool {
        self.inputs.iter().all(|row| {
            match (&row.before, matching_input(inputs, &row.desired.target)) {
                (None, None) => true,
                (Some(before), Some(now)) => before.same_values(now),
                _ => false,
            }
        })
    }
}

impl ReviewedPlan {
    pub(crate) fn is_fresh(&self, now: Instant) -> bool {
        self.plan.is_fresh(now)
    }

    pub(crate) fn with_id(mut self, id: Generation) -> Self {
        self.plan.id = id;
        self
    }

    pub(crate) fn id(&self) -> Generation {
        self.plan.id()
    }

    pub(crate) fn epoch(&self) -> Generation {
        self.plan.epoch()
    }

    pub(crate) fn scope(&self) -> &ProductionScope {
        self.plan.scope()
    }

    pub(crate) fn name(&self) -> &str {
        self.plan.name()
    }

    pub(crate) fn inputs(&self) -> &[PlannedInput] {
        self.plan.inputs()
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

/// One step a transition changed. The controller logs it; the domain does not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StepNote {
    pub(crate) preset: String,
    pub(crate) input: String,
    pub(crate) outcome: PresetOutcome,
}

#[derive(Debug, Clone)]
pub(crate) struct PresetRun {
    plan: ReviewedPlan,
    outcomes: Vec<PresetOutcome>,
}

impl PresetRun {
    /// One pending step per reviewed input, in input order.
    pub(crate) fn start(plan: ReviewedPlan) -> Self {
        let outcomes = vec![PresetOutcome::default(); plan.inputs().len()];
        Self { plan, outcomes }
    }

    pub(crate) fn plan(&self) -> &ReviewedPlan {
        &self.plan
    }

    pub(crate) fn outcomes(&self) -> &[PresetOutcome] {
        &self.outcomes
    }

    pub(crate) fn active(&self) -> bool {
        self.outcomes.iter().any(|row| !row.phase.done())
    }

    pub(crate) fn matches(&self, epoch: Generation, id: Generation) -> bool {
        self.plan.epoch() == epoch && self.plan.id() == id
    }

    /// Records `outcome` when the step is still open and the outcome differs.
    ///
    /// A finished step stays as it is, so a late failure cannot erase a result
    /// that already settled.
    pub(crate) fn step_done(&mut self, index: usize, outcome: PresetOutcome) -> Option<StepNote> {
        let input = self.plan.inputs().get(index)?.desired.target.name.clone();
        let previous = self.outcomes.get_mut(index)?;
        if previous.phase.done() || *previous == outcome {
            return None;
        }
        *previous = outcome.clone();
        Some(StepNote {
            preset: self.plan.name().to_string(),
            input,
            outcome,
        })
    }

    /// Fails every open step with `detail`. A finished step is left alone.
    pub(crate) fn step_failed(&mut self, detail: impl Into<String>) -> Vec<StepNote> {
        let detail = detail.into();
        let mut notes = Vec::new();
        for index in 0..self.outcomes.len() {
            let outcome = PresetOutcome {
                phase: PresetPhase::Failed,
                detail: Some(detail.clone()),
                ..PresetOutcome::default()
            };
            if let Some(note) = self.step_done(index, outcome) {
                notes.push(note);
            }
        }
        notes
    }

    /// Closes every open step. One that never started is cancelled. One that
    /// started, even without a result, is unconfirmed. A settled step stays.
    pub(crate) fn finish(&mut self) -> Vec<StepNote> {
        let mut notes = Vec::new();
        for index in 0..self.outcomes.len() {
            if self.outcomes[index].phase.done() {
                continue;
            }
            let mut outcome = std::mem::take(&mut self.outcomes[index]);
            outcome.phase = if outcome.phase == PresetPhase::Pending {
                PresetPhase::Cancelled
            } else {
                PresetPhase::Unconfirmed
            };
            if let Some(note) = self.step_done(index, outcome) {
                notes.push(note);
            }
        }
        notes
    }

    /// Folds one session-terminal acknowledgement into the step.
    ///
    /// A step that already settled keeps its phase. Anything still pending,
    /// cancelled or without a readback becomes unconfirmed once a change was
    /// dispatched or acknowledged, and cancelled when nothing was sent.
    pub(crate) fn fold_terminal(
        &mut self,
        index: usize,
        property: PresetProperty,
        dispatched: bool,
        acknowledged: bool,
    ) {
        let Some(outcome) = self.outcomes.get_mut(index) else {
            return;
        };
        if acknowledged {
            match property {
                PresetProperty::Gain => outcome.gain_ack = true,
                PresetProperty::Mute => outcome.mute_ack = true,
            }
        }
        if !outcome.phase.done()
            || matches!(
                outcome.phase,
                PresetPhase::Cancelled | PresetPhase::Unconfirmed
            )
        {
            outcome.phase = if dispatched
                || outcome.gain_ack
                || outcome.mute_ack
                || outcome.phase == PresetPhase::Unconfirmed
            {
                PresetPhase::Unconfirmed
            } else {
                PresetPhase::Cancelled
            };
        }
    }
}

#[cfg(test)]
mod tests;

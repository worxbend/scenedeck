use super::AppState;
use crate::domain::{
    audio::preset::{PresetOutcome, PresetPhase, PresetPlan, PresetRun, ReviewedPlan, StepNote},
    reporting::activity::ActivityOrigin,
    revision::Generation,
};
use crate::fl;
use crate::infra::clock::Now;
use crate::infra::i18n::LANGUAGE_LOADER;
use crate::presentation::audio::preset_outcome_description;

impl AppState {
    pub(crate) fn start_preset(
        &mut self,
        plan: impl Into<PresetPlan>,
        now: Now,
    ) -> Option<ReviewedPlan> {
        let plan = plan.into();
        let recorded = plan.recorded();
        let reviewed = plan.review(&recorded)?;
        if !reviewed.is_fresh(now.instant)
            || reviewed.epoch() != self.workspace.epoch
            || reviewed.scope() != self.workflow_scope()
            || !self.obs_status.is_connected()
            || self.preset_run.as_ref().is_some_and(PresetRun::active)
        {
            return None;
        }
        self.preset_serial.advance();
        let reviewed = reviewed.with_id(self.preset_serial);
        let name = reviewed.name().to_string();
        self.preset_run = Some(PresetRun::start(reviewed.clone()));
        self.workspace.mark_dirty();
        self.workspace.log(
            ActivityOrigin::Requested,
            format!("{}: {}", fl!(LANGUAGE_LOADER, "preset-apply"), name),
            now.unix_ms,
        );
        Some(reviewed)
    }
    pub(crate) fn preset_progress(
        &mut self,
        epoch: Generation,
        id: Generation,
        index: usize,
        outcome: PresetOutcome,
        now: Now,
    ) {
        let workspace_epoch = self.workspace.epoch;
        let Some(note) = self.preset_run.as_mut().and_then(|run| {
            (run.matches(epoch, id) && epoch == workspace_epoch)
                .then(|| run.step_done(index, outcome))
                .flatten()
        }) else {
            return;
        };
        self.log_preset(note, now);
    }
    pub(crate) fn reject_preset(&mut self, epoch: Generation, id: Generation, now: Now) {
        let workspace_epoch = self.workspace.epoch;
        let detail = fl!(LANGUAGE_LOADER, "preset-unavailable");
        let Some(notes) = self.preset_run.as_mut().and_then(|run| {
            (run.matches(epoch, id) && epoch == workspace_epoch).then(|| run.step_failed(detail))
        }) else {
            return;
        };
        for note in notes {
            self.log_preset(note, now);
        }
    }
    pub(crate) fn retire_preset(&mut self, now: Now) {
        let workspace_epoch = self.workspace.epoch;
        let Some(notes) = self
            .preset_run
            .as_mut()
            .and_then(|run| (run.plan().epoch() == workspace_epoch).then(|| run.finish()))
        else {
            return;
        };
        for note in notes {
            self.log_preset(note, now);
        }
    }
    pub(crate) fn preset_terminal(
        &mut self,
        operation: &super::super::lifecycle::OperationEvidence,
    ) {
        use super::super::lifecycle::OperationKind;
        let OperationKind::AudioPreset {
            epoch,
            run: id,
            index,
            property,
            ..
        } = operation.kind
        else {
            return;
        };
        let Some(run) = self
            .preset_run
            .as_mut()
            .filter(|run| run.matches(epoch, id))
        else {
            return;
        };
        run.fold_terminal(
            index,
            property,
            operation.dispatched,
            operation.acknowledged,
        );
        // The session terminal audit records this evidence with its original report.
    }

    fn log_preset(&mut self, note: StepNote, now: Now) {
        let origin = if matches!(
            note.outcome.phase,
            PresetPhase::Failed | PresetPhase::Unconfirmed
        ) {
            ActivityOrigin::Failed
        } else {
            ActivityOrigin::Observed
        };
        let description = format!(
            "{} · {}: {}",
            note.preset,
            note.input,
            preset_outcome_description(&note.outcome)
        );
        self.workspace.log(origin, description, now.unix_ms);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::audio::preset::{
        PlannedInput, PresetGain, PresetInput, PresetProperty, PRESET_REVIEW_WINDOW,
    };
    use crate::domain::connection::status::ObsStatus;
    use crate::{
        controller::lifecycle::{OperationEvidence, OperationKind},
        domain::kernel::{
            identity::{ActionTarget, ObsUuid},
            scope::ProductionScope,
        },
    };
    fn fixture() -> (AppState, PresetPlan) {
        let mut state = crate::controller::test_support::state::app_state();
        state.obs_status = ObsStatus::Connected {
            obs_version: "fixture".into(),
        };
        state.scope.connect("fixture:4455".into());
        state.scope.set_collection(Some("Show"));
        let input = PresetInput {
            target: ActionTarget {
                name: "Mic".into(),
                uuid: ObsUuid::parse("one"),
            },
            gain: PresetGain::try_from(0.5).unwrap(),
            muted: false,
        };
        let plan = PresetPlan::draft(
            Generation::default(),
            state.workspace.epoch,
            "Interview",
            ProductionScope {
                endpoint: "fixture:4455".into(),
                collection: "Show".into(),
            },
            Now::fixture(0).instant,
            vec![PlannedInput {
                desired: input.clone(),
                before: Some(input),
            }],
        );
        (state, plan)
    }
    #[test]
    fn retirement_retains_partial_acknowledgements_without_replaying_or_crossing_runs() {
        let (mut state, plan) = fixture();
        let plan = state.start_preset(plan, Now::fixture(0)).unwrap();
        assert!(state.start_preset(plan.clone(), Now::fixture(0)).is_none());
        state.preset_progress(
            plan.epoch(),
            plan.id(),
            0,
            PresetOutcome {
                phase: PresetPhase::Running,
                ..Default::default()
            },
            Now::fixture(0),
        );
        state.invalidate_collection_runtime(Now::fixture(0));
        assert_eq!(
            state.preset_run.as_ref().unwrap().outcomes()[0].phase,
            PresetPhase::Unconfirmed
        );
        state.preset_progress(
            plan.epoch(),
            plan.id(),
            0,
            PresetOutcome {
                phase: PresetPhase::Observed,
                ..Default::default()
            },
            Now::fixture(0),
        );
        assert_eq!(
            state.preset_run.as_ref().unwrap().outcomes()[0].phase,
            PresetPhase::Unconfirmed
        );
        let mut evidence = OperationEvidence {
            id: 1,
            kind: OperationKind::AudioPreset {
                epoch: plan.epoch(),
                run: plan.id(),
                index: 0,
                property: PresetProperty::Gain,
                input: plan.inputs()[0].desired.target.clone(),
            },
            endpoint: plan.scope().endpoint.clone(),
            collection: 0,
            dispatched: true,
            acknowledged: true,
            uncertain: false,
            completed: true,
            failure: None,
        };
        state.preset_terminal(&evidence);
        assert!(state.preset_run.as_ref().unwrap().outcomes()[0].gain_ack);
        evidence.dispatched = false;
        evidence.acknowledged = false;
        state.preset_terminal(&evidence);
        assert_eq!(
            state.preset_run.as_ref().unwrap().outcomes()[0].phase,
            PresetPhase::Unconfirmed
        );
        state.scope.set_collection(Some("Show"));
        let mut next = PresetPlan::from(plan.clone());
        next.set_epoch(state.workspace.epoch);
        let next = state.start_preset(next, Now::fixture(0)).unwrap();
        assert_ne!(next.id(), plan.id());
        state.preset_terminal(&evidence);
        assert_eq!(
            state.preset_run.as_ref().unwrap().outcomes()[0],
            PresetOutcome::default()
        );
    }
    #[test]
    fn duplicate_or_out_of_order_completions_cannot_erase_confirmed_results() {
        let (mut state, plan) = fixture();
        let plan = state.start_preset(plan, Now::fixture(0)).unwrap();
        let observed = PresetOutcome {
            phase: PresetPhase::Observed,
            gain_ack: true,
            observed: Some(plan.inputs()[0].desired.clone()),
            ..Default::default()
        };
        state.preset_progress(
            plan.epoch(),
            plan.id(),
            0,
            observed.clone(),
            Now::fixture(0),
        );
        state.preset_progress(
            plan.epoch(),
            plan.id(),
            0,
            PresetOutcome::default(),
            Now::fixture(0),
        );
        state.reject_preset(plan.epoch(), plan.id(), Now::fixture(0));
        assert_eq!(state.preset_run.as_ref().unwrap().outcomes()[0], observed);
        let stale = Now::fixture(PRESET_REVIEW_WINDOW.as_millis() as u64 + 1_000);
        assert!(state.start_preset(plan, stale).is_none());
    }
}

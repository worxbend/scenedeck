use super::*;
use crate::domain::audio::preset::PresetGain;
use crate::domain::kernel::identity::ObsUuid;

fn input(name: &str, muted: bool) -> PresetInput {
    PresetInput {
        target: InputRef {
            name: name.into(),
            uuid: ObsUuid::parse(name),
        },
        muted,
        gain: PresetGain::try_from(1.0).unwrap(),
    }
}

fn row(name: &str) -> PlannedInput {
    let desired = input(name, false);
    let mut before = desired.clone();
    before.muted = true;
    PlannedInput {
        desired,
        before: Some(before),
    }
}

fn draft(name: impl Into<String>, scope: ProductionScope, inputs: Vec<PlannedInput>) -> PresetPlan {
    PresetPlan::draft(
        Generation::default(),
        Generation::default(),
        name,
        scope,
        Instant::now(),
        inputs,
    )
}

fn show(inputs: Vec<PlannedInput>) -> PresetPlan {
    draft(
        "Interview",
        ProductionScope {
            endpoint: "obs:4455".into(),
            collection: "Show".into(),
        },
        inputs,
    )
}

fn open() -> PresetRun {
    let plan = show(vec![row("Mic"), row("Music")]);
    let recorded = plan.recorded();
    PresetRun::start(plan.review(&recorded).expect("plan"))
}

#[test]
fn a_plan_dispatches_through_its_review_window_and_never_before_its_review() {
    let reviewed = Instant::now();
    let plan = PresetPlan::draft(
        Generation::default(),
        Generation::default(),
        String::new(),
        ProductionScope::default(),
        reviewed,
        Vec::new(),
    );
    assert!(plan.is_fresh(reviewed));
    assert!(plan.is_fresh(reviewed + PRESET_REVIEW_WINDOW));
    assert!(!plan.is_fresh(reviewed + PRESET_REVIEW_WINDOW + Duration::from_nanos(1)));
    assert!(!PresetPlan::draft(
        Generation::default(),
        Generation::default(),
        String::new(),
        ProductionScope::default(),
        reviewed + Duration::from_millis(1),
        Vec::new(),
    )
    .is_fresh(reviewed));
}

#[test]
fn review_parses_a_plan_once_and_refuses_a_bad_name_limit_or_changed_input() {
    let plan = show(vec![row("Mic")]);
    let recorded = plan.recorded();
    assert!(plan.review(&recorded).is_some());
    assert!(plan.holds(Instant::now()));
    assert!(!plan.holds(Instant::now() + PRESET_REVIEW_WINDOW + Duration::from_secs(1)));

    let mut changed = recorded.clone();
    changed[0].muted = !changed[0].muted;
    assert!(plan.review(&changed).is_none());
    assert!(plan.review(&[]).is_none());

    let mut appeared = input("Mic", true);
    appeared.muted = false;
    assert!(show(vec![PlannedInput {
        desired: input("Mic", false),
        before: None,
    }])
    .review(std::slice::from_ref(&appeared))
    .is_none());

    assert!(draft(" ", plan.scope().clone(), vec![row("Mic")])
        .review(&recorded)
        .is_none());
    assert!(
        draft("n".repeat(81), plan.scope().clone(), vec![row("Mic")])
            .review(&recorded)
            .is_none()
    );
    assert!(show(Vec::new()).review(&[]).is_none());
    assert!(show(vec![row("Mic"), row("Mic")])
        .review(&recorded)
        .is_none());
    assert!(
        draft("Interview", ProductionScope::default(), vec![row("Mic")])
            .review(&recorded)
            .is_none()
    );

    let mut mismatched = row("Mic");
    mismatched.before.as_mut().unwrap().target.uuid = ObsUuid::parse("other");
    let mismatched = show(vec![mismatched]);
    let recorded = mismatched.recorded();
    assert!(mismatched.review(&recorded).is_none());
}

#[test]
fn start_opens_a_pending_step_for_each_input() {
    let run = open();
    assert_eq!(run.outcomes().len(), 2);
    assert!(run
        .outcomes()
        .iter()
        .all(|row| row.phase == PresetPhase::Pending));
    assert!(run.active());
    assert!(run.matches(Generation::default(), Generation::default()));
}

#[test]
fn step_done_records_one_result_and_a_repeat_does_not_replace_it() {
    let mut run = open();
    let running = PresetOutcome {
        phase: PresetPhase::Running,
        ..PresetOutcome::default()
    };
    let note = run.step_done(0, running.clone()).expect("first");
    assert_eq!(note.preset, "Interview");
    assert_eq!(note.input, "Mic");
    assert!(run.step_done(0, running).is_none());
    let observed = PresetOutcome {
        phase: PresetPhase::Observed,
        gain_ack: true,
        ..PresetOutcome::default()
    };
    assert!(run.step_done(0, observed.clone()).is_some());
    assert!(run.step_done(0, PresetOutcome::default()).is_none());
    assert_eq!(run.outcomes()[0], observed);
    assert!(run.step_done(9, observed).is_none());
}

#[test]
fn step_failed_fails_open_steps_and_leaves_a_finished_step() {
    let mut run = open();
    let observed = PresetOutcome {
        phase: PresetPhase::Observed,
        gain_ack: true,
        ..PresetOutcome::default()
    };
    run.step_done(0, observed.clone()).unwrap();
    let notes = run.step_failed("gone");
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].input, "Music");
    assert_eq!(notes[0].outcome.phase, PresetPhase::Failed);
    assert_eq!(notes[0].outcome.detail.as_deref(), Some("gone"));
    assert_eq!(run.outcomes()[0], observed);
    assert!(!run.active());
}

#[test]
fn finish_cancels_a_pending_step_and_leaves_a_started_step_unconfirmed() {
    let mut run = open();
    run.step_done(
        1,
        PresetOutcome {
            phase: PresetPhase::Observed,
            ..PresetOutcome::default()
        },
    )
    .unwrap();
    run.step_done(
        0,
        PresetOutcome {
            phase: PresetPhase::Running,
            gain_ack: true,
            ..PresetOutcome::default()
        },
    )
    .unwrap();
    let notes = run.finish();
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].input, "Mic");
    assert_eq!(run.outcomes()[0].phase, PresetPhase::Unconfirmed);
    assert!(run.outcomes()[0].gain_ack);
    assert_eq!(run.outcomes()[1].phase, PresetPhase::Observed);
    assert!(!run.active());
    assert!(run.finish().is_empty());
}

#[test]
fn fold_terminal_keeps_an_acknowledgement_and_does_not_reopen_a_settled_step() {
    let mut run = open();
    run.fold_terminal(0, PresetProperty::Gain, false, true);
    assert!(run.outcomes()[0].gain_ack);
    assert_eq!(run.outcomes()[0].phase, PresetPhase::Unconfirmed);
    run.step_done(
        1,
        PresetOutcome {
            phase: PresetPhase::Observed,
            ..PresetOutcome::default()
        },
    )
    .unwrap();
    run.fold_terminal(1, PresetProperty::Mute, true, true);
    assert!(run.outcomes()[1].mute_ack);
    assert_eq!(run.outcomes()[1].phase, PresetPhase::Observed);
    let mut fresh = open();
    fresh.fold_terminal(0, PresetProperty::Mute, false, false);
    assert_eq!(fresh.outcomes()[0].phase, PresetPhase::Cancelled);
    assert!(!fresh.outcomes()[0].mute_ack);
}

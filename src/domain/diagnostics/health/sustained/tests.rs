//! Timing invariants of the hysteresis engine, fed with explicit `Instant`s.
//!
//! Most tests use a policy whose max gap is shorter than its raise window,
//! so a gap and a raise boundary never coincide. The clear window is always
//! the engine's `CLEAR_AFTER`.
use super::*;

const GAP: Duration = Duration::from_secs(2);
const RAISE: Duration = Duration::from_secs(5);
/// Sample spacing for continuous runs; shorter than `GAP`.
const STEP: Duration = Duration::from_secs(1);
const EPSILON: Duration = Duration::from_millis(1);

fn engine() -> Sustained {
    Sustained::new(GAP, RAISE)
}

/// Observes `condition` every `STEP` from `from`, ending with a sample at exactly `until`.
fn run(engine: &mut Sustained, condition: Option<bool>, from: Instant, until: Instant) {
    let mut at = from;
    while at < until {
        engine.observe(condition, at);
        at += STEP;
    }
    engine.observe(condition, until);
}

/// Raises `engine` with a breach that starts at `start`; returns the raising sample's time.
fn raise(engine: &mut Sustained, start: Instant) -> Instant {
    let raised_at = start + RAISE;
    run(engine, Some(true), start, raised_at);
    assert_eq!(engine.phase(raised_at), Some(AlertPhase::Active));
    raised_at
}

/// Clears a raised `engine` with healthy samples from `from`; returns the clearing sample's time.
fn clear(engine: &mut Sustained, from: Instant) -> Instant {
    let cleared_at = from + CLEAR_AFTER;
    run(engine, Some(false), from, cleared_at);
    assert_eq!(engine.phase(cleared_at), None);
    cleared_at
}

#[test]
fn a_breach_raises_exactly_when_it_has_lasted_the_raise_window() {
    let start = Instant::now();
    let mut engine = engine();

    run(&mut engine, Some(true), start, start + RAISE - EPSILON);
    assert_eq!(engine.phase(start + RAISE - EPSILON), None);

    engine.observe(Some(true), start + RAISE);
    assert_eq!(engine.phase(start + RAISE), Some(AlertPhase::Active));
}

#[test]
fn the_default_engine_raises_after_raise_after_of_breach() {
    let start = Instant::now();
    let mut engine = Sustained::default();

    run(
        &mut engine,
        Some(true),
        start,
        start + RAISE_AFTER - EPSILON,
    );
    assert_eq!(engine.phase(start + RAISE_AFTER - EPSILON), None);

    engine.observe(Some(true), start + RAISE_AFTER);
    assert_eq!(engine.phase(start + RAISE_AFTER), Some(AlertPhase::Active));
}

#[test]
fn a_healthy_sample_restarts_the_raise_window() {
    let start = Instant::now();
    let mut engine = engine();
    run(&mut engine, Some(true), start, start + RAISE - EPSILON);

    let resumed = start + RAISE;
    engine.observe(Some(false), resumed);
    run(
        &mut engine,
        Some(true),
        resumed + STEP,
        resumed + STEP + RAISE - EPSILON,
    );
    assert_eq!(engine.phase(resumed + STEP + RAISE - EPSILON), None);

    engine.observe(Some(true), resumed + STEP + RAISE);
    assert_eq!(
        engine.phase(resumed + STEP + RAISE),
        Some(AlertPhase::Active)
    );
}

#[test]
fn an_unknown_condition_restarts_the_raise_window() {
    let start = Instant::now();
    let mut engine = engine();
    run(&mut engine, Some(true), start, start + RAISE - EPSILON);

    let resumed = start + RAISE;
    engine.observe(None, resumed);
    run(
        &mut engine,
        Some(true),
        resumed + STEP,
        resumed + STEP + RAISE - EPSILON,
    );
    assert_eq!(engine.phase(resumed + STEP + RAISE - EPSILON), None);
}

#[test]
fn a_gap_longer_than_max_gap_restarts_the_raise_window() {
    let start = Instant::now();
    let mut engine = engine();
    engine.observe(Some(true), start);

    let resumed = start + GAP + EPSILON;
    run(&mut engine, Some(true), resumed, resumed + RAISE - EPSILON);
    assert_eq!(engine.phase(resumed + RAISE - EPSILON), None);

    engine.observe(Some(true), resumed + RAISE);
    assert_eq!(engine.phase(resumed + RAISE), Some(AlertPhase::Active));
}

#[test]
fn a_gap_of_exactly_max_gap_keeps_the_breach_continuous() {
    let start = Instant::now();
    let mut engine = engine();

    for at in [start, start + GAP, start + GAP * 2, start + RAISE] {
        engine.observe(Some(true), at);
    }

    assert_eq!(engine.phase(start + RAISE), Some(AlertPhase::Active));
}

#[test]
fn a_raised_alert_holds_active_while_the_breach_continues() {
    let mut engine = engine();
    let raised_at = raise(&mut engine, Instant::now());

    let later = raised_at + CLEAR_AFTER * 3;
    run(&mut engine, Some(true), raised_at, later);

    assert_eq!(engine.phase(later), Some(AlertPhase::Active));
}

#[test]
fn a_healthy_sample_moves_a_raised_alert_to_recovering() {
    let mut engine = engine();
    let raised_at = raise(&mut engine, Instant::now());

    engine.observe(Some(false), raised_at + STEP);

    assert_eq!(engine.phase(raised_at + STEP), Some(AlertPhase::Recovering));
}

#[test]
fn a_raised_alert_clears_exactly_when_healthy_samples_span_clear_after() {
    let mut engine = engine();
    let healthy_from = raise(&mut engine, Instant::now()) + STEP;

    run(
        &mut engine,
        Some(false),
        healthy_from,
        healthy_from + CLEAR_AFTER - EPSILON,
    );
    assert_eq!(
        engine.phase(healthy_from + CLEAR_AFTER - EPSILON),
        Some(AlertPhase::Recovering)
    );

    engine.observe(Some(false), healthy_from + CLEAR_AFTER);
    assert_eq!(engine.phase(healthy_from + CLEAR_AFTER), None);
}

#[test]
fn a_breach_during_recovery_returns_to_active_and_restarts_the_cooldown() {
    let mut engine = engine();
    let healthy_from = raise(&mut engine, Instant::now()) + STEP;
    run(
        &mut engine,
        Some(false),
        healthy_from,
        healthy_from + CLEAR_AFTER - EPSILON,
    );

    let relapse = healthy_from + CLEAR_AFTER;
    engine.observe(Some(true), relapse);
    assert_eq!(engine.phase(relapse), Some(AlertPhase::Active));

    let recovered_from = relapse + STEP;
    run(
        &mut engine,
        Some(false),
        recovered_from,
        recovered_from + CLEAR_AFTER - EPSILON,
    );
    assert_eq!(
        engine.phase(recovered_from + CLEAR_AFTER - EPSILON),
        Some(AlertPhase::Recovering)
    );
}

#[test]
fn a_gap_longer_than_max_gap_restarts_the_cooldown() {
    let mut engine = engine();
    let healthy_from = raise(&mut engine, Instant::now()) + STEP;
    engine.observe(Some(false), healthy_from);

    let resumed = healthy_from + GAP + EPSILON;
    run(
        &mut engine,
        Some(false),
        resumed,
        resumed + CLEAR_AFTER - EPSILON,
    );

    assert_eq!(
        engine.phase(resumed + CLEAR_AFTER - EPSILON),
        Some(AlertPhase::Recovering)
    );
}

#[test]
fn after_clearing_a_new_breach_needs_the_full_raise_window_again() {
    let mut engine = engine();
    let raised_at = raise(&mut engine, Instant::now());
    let relapse = clear(&mut engine, raised_at + STEP) + STEP;

    run(&mut engine, Some(true), relapse, relapse + RAISE - EPSILON);
    assert_eq!(engine.phase(relapse + RAISE - EPSILON), None);

    engine.observe(Some(true), relapse + RAISE);
    assert_eq!(engine.phase(relapse + RAISE), Some(AlertPhase::Active));
}

#[test]
fn a_raised_alert_goes_unobserved_once_its_last_sample_is_older_than_max_gap() {
    let mut engine = engine();
    let raised_at = raise(&mut engine, Instant::now());

    assert_eq!(engine.phase(raised_at + GAP), Some(AlertPhase::Active));
    assert_eq!(
        engine.phase(raised_at + GAP + EPSILON),
        Some(AlertPhase::Unobserved)
    );
}

#[test]
fn an_unknown_condition_leaves_a_raised_alert_unobserved() {
    let mut engine = engine();
    let raised_at = raise(&mut engine, Instant::now());

    engine.observe(None, raised_at + STEP);

    assert_eq!(engine.phase(raised_at + STEP), Some(AlertPhase::Unobserved));
}

#[test]
fn an_unavailable_source_leaves_a_raised_alert_unobserved() {
    let mut engine = engine();
    let raised_at = raise(&mut engine, Instant::now());

    engine.unavailable();

    assert_eq!(engine.phase(raised_at), Some(AlertPhase::Unobserved));
}

#[test]
fn duplicate_and_out_of_order_samples_are_ignored() {
    let start = Instant::now();
    let mut engine = engine();
    engine.observe(Some(true), start);
    engine.observe(Some(true), start + GAP);

    engine.observe(Some(false), start + GAP);
    engine.observe(Some(false), start + STEP);
    run(&mut engine, Some(true), start + GAP + STEP, start + RAISE);

    assert_eq!(engine.phase(start + RAISE), Some(AlertPhase::Active));
}

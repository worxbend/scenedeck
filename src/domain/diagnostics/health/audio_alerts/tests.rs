use super::*;
use crate::domain::diagnostics::health::{AlertPhase, AudioAlert};
use crate::domain::kernel::identity::{ActionTarget, InputRef, ObsUuid};

fn silence(target: &ActionTarget) -> AlertKind {
    AlertKind::Audio(AudioAlert::Silence(InputRef {
        name: target.name.clone(),
        uuid: target.uuid.clone(),
    }))
}

fn clipping(target: &ActionTarget) -> AlertKind {
    AlertKind::Audio(AudioAlert::Clipping(InputRef {
        name: target.name.clone(),
        uuid: target.uuid.clone(),
    }))
}
use crate::domain::test_support::{audio::observed_input, meter::input_levels_from_mul};

struct Fixture {
    start: Instant,
    rules: Vec<AudioRule>,
    inputs: Vec<InputIdentity>,
    audio: Vec<AudioInput>,
    levels: InputLevelSnapshot,
    monitor: AudioAlerts,
}
impl Fixture {
    fn new() -> Self {
        let target = ActionTarget {
            name: "Mic".into(),
            uuid: ObsUuid::parse("mic-id"),
        };
        Self {
            start: Instant::now(),
            rules: vec![AudioRule {
                target: target.clone(),
                enabled: true,
                silence: true,
                clipping: true,
            }],
            inputs: vec![InputIdentity {
                target,
                kind: "audio".into(),
            }],
            audio: vec![
                observed_input("Mic", false, 1.0, 0.0).with_identity(ObsUuid::parse("mic-id"))
            ],
            levels: InputLevelSnapshot::default(),
            monitor: AudioAlerts::default(),
        }
    }
    fn tick(&mut self, second: u64) {
        self.observe_at(self.start + Duration::from_secs(second));
    }
    fn observe_at(&mut self, now: Instant) {
        self.monitor.observe(
            Some((1, 1)),
            &self.rules,
            AudioSnapshot {
                inputs: Some(&self.inputs),
                audio: &self.audio,
                levels: &self.levels,
            },
            now,
        );
    }
    fn feed(&mut self, second: u64, peak: f32, pre_fader: f32) {
        self.levels.update_at(
            vec![input_levels_from_mul(
                self.inputs[0].target.name.clone().into(),
                &[[peak, peak, pre_fader]],
            )],
            self.start + Duration::from_secs(second),
        );
        self.tick(second);
    }
    fn alerts(&self, second: u64) -> Vec<Alert> {
        self.monitor
            .alerts(self.start + Duration::from_secs(second))
    }
}

#[test]
fn duplicate_rules_are_unavailable_until_resolved() {
    let mut f = Fixture::new();
    f.rules.push(f.rules[0].clone());
    for second in 0..=20 {
        f.feed(second, 0.0, 0.0);
        assert!(f.alerts(second).is_empty());
    }
    assert!(f
        .monitor
        .states(f.start + Duration::from_secs(20))
        .iter()
        .all(|(_, state)| *state == AudioState::Unavailable));
    f.rules.pop();
    f.feed(21, 0.0, 0.0);
    assert!(f.alerts(21).is_empty());
}

#[test]
fn ticks_without_a_new_reading_reevaluate_only_after_a_quarter_second() {
    let mut f = Fixture::new();
    f.feed(0, 0.1, 0.1);
    f.inputs.clear();
    let soon = f.start + Duration::from_millis(100);
    f.observe_at(soon);
    assert_eq!(f.monitor.states(soon)[0].1, AudioState::Monitoring);
    let later = f.start + REEVALUATE_AFTER;
    f.observe_at(later);
    assert_eq!(f.monitor.states(later)[0].1, AudioState::Missing);
}

#[test]
fn a_new_reading_or_a_rule_change_is_evaluated_at_once() {
    let mut f = Fixture::new();
    f.feed(0, 0.1, 0.1);
    f.inputs[0].target.uuid = ObsUuid::parse("replacement");
    let reading = f.start + Duration::from_millis(50);
    f.levels.update_at(
        vec![input_levels_from_mul("Mic".into(), &[[0.1; 3]])],
        reading,
    );
    f.observe_at(reading);
    assert_eq!(f.monitor.states(reading)[0].1, AudioState::Missing);
    f.rules[0].enabled = false;
    let edited = f.start + Duration::from_millis(100);
    f.observe_at(edited);
    assert_eq!(f.monitor.states(edited)[0].1, AudioState::Disabled);
}

#[test]
fn audio_failure_and_recovery_require_distinct_sustained_observations() {
    let mut f = Fixture::new();
    for second in 0..=15 {
        f.feed(second, 0.0, 0.1);
    }
    assert_eq!(
        f.alerts(15),
        [Alert {
            kind: silence(&f.rules[0].target),
            phase: AlertPhase::Active,
            event_id: None
        }]
    );
    for second in 16..=25 {
        f.feed(second, 0.1, 0.1);
        assert_eq!(f.alerts(second)[0].phase, AlertPhase::Recovering);
    }
    f.feed(26, 0.1, 0.1);
    assert!(f.alerts(26).is_empty());
    f.feed(27, 0.1, 1.0);
    assert!(f.alerts(27).is_empty());
    f.feed(28, 0.1, 1.0);
    assert_eq!(f.alerts(28)[0].kind, clipping(&f.rules[0].target));
    f.feed(29, 0.1, 0.1);
    assert_eq!(f.alerts(29)[0].phase, AlertPhase::Recovering);
    f.feed(30, 0.1, 1.0);
    assert_eq!(f.alerts(30)[0].phase, AlertPhase::Active);
}

#[test]
fn frozen_invalid_missing_and_delayed_meters_never_mean_silence_or_recovery() {
    let mut f = Fixture::new();
    f.feed(0, 0.0, 0.0);
    for second in 1..=20 {
        f.tick(second);
        assert!(f.alerts(second).is_empty());
    }
    assert_eq!(
        f.monitor.states(f.start + Duration::from_secs(20))[0].1,
        AudioState::Unavailable
    );
    for second in 21..=40 {
        f.feed(second, f32::NAN, f32::NAN);
        assert!(f.alerts(second).is_empty());
    }
    for second in 41..=56 {
        f.feed(second, 0.0, 0.0);
    }
    assert_eq!(f.alerts(56)[0].phase, AlertPhase::Active);
    // The UI's later clock cannot make an old healthy observation recover.
    for second in 57..=70 {
        f.tick(second);
        assert_eq!(
            f.alerts(second)[0].phase,
            if second <= 58 {
                AlertPhase::Active
            } else {
                AlertPhase::Unobserved
            }
        );
    }
    f.levels
        .update_at(vec![], f.start + Duration::from_secs(71));
    f.tick(71);
    assert_eq!(f.alerts(71)[0].phase, AlertPhase::Unobserved);
    for second in 72..=90 {
        f.feed(second, -1.0, 0.1);
        assert_eq!(f.alerts(second)[0].phase, AlertPhase::Unobserved);
    }
}

#[test]
fn scope_configuration_and_enable_changes_retire_old_evidence() {
    let mut f = Fixture::new();
    for second in 0..=15 {
        f.feed(second, 0.0, 0.0);
    }
    f.rules[0].enabled = false;
    f.tick(16);
    assert!(f.alerts(16).is_empty());
    assert_eq!(
        f.monitor.states(f.start + Duration::from_secs(16))[0].1,
        AudioState::Disabled
    );
    f.rules[0].enabled = true;
    f.tick(17);
    assert_eq!(
        f.monitor.states(f.start + Duration::from_secs(17))[0].1,
        AudioState::Unavailable
    );
    for second in 18..=32 {
        f.feed(second, 0.0, 0.0);
        assert!(f.alerts(second).is_empty());
    }
    f.feed(33, 0.0, 0.0);
    assert_eq!(f.alerts(33).len(), 1);
    f.monitor.observe(
        None,
        &f.rules,
        AudioSnapshot {
            inputs: Some(&f.inputs),
            audio: &f.audio,
            levels: &f.levels,
        },
        f.start + Duration::from_secs(34),
    );
    assert!(f.monitor.states(f.start).is_empty());
    assert!(f.alerts(34).is_empty());
    f.tick(35);
    assert!(f.alerts(35).is_empty());
}

#[test]
fn uuid_renames_follow_current_names_but_name_reuse_and_ambiguity_are_missing() {
    let mut f = Fixture::new();
    f.feed(0, 0.1, 0.1);
    f.inputs[0].target.name = "Renamed".into();
    f.audio[0].id = "Renamed".into();
    f.feed(1, 0.1, 0.1);
    assert_eq!(
        f.monitor.states(f.start + Duration::from_secs(1))[0],
        ("Renamed".into(), AudioState::Monitoring)
    );
    f.inputs[0].target.name = "Mic".into();
    f.inputs[0].target.uuid = ObsUuid::parse("replacement");
    f.feed(2, 0.0, 0.0);
    assert_eq!(
        f.monitor.states(f.start + Duration::from_secs(2))[0].1,
        AudioState::Missing
    );
    f.inputs[0].target = f.rules[0].target.clone();
    f.inputs.push(f.inputs[0].clone());
    f.feed(3, 0.0, 0.0);
    assert_eq!(
        f.monitor.states(f.start + Duration::from_secs(3))[0].1,
        AudioState::Missing
    );
    assert!(f.alerts(3).is_empty());
}

#[test]
fn mute_is_a_silence_condition_only_with_fresh_identity_and_meter_evidence() {
    let mut f = Fixture::new();
    f.audio[0].muted = true;
    for second in 0..=15 {
        f.feed(second, 1.0, 1.0);
    }
    assert_eq!(
        f.alerts(15)
            .iter()
            .map(|alert| alert.kind.clone())
            .collect::<Vec<_>>(),
        [silence(&f.rules[0].target)]
    );
    assert_eq!(
        f.monitor.states(f.start + Duration::from_secs(15))[0].1,
        AudioState::Muted
    );
    f.audio.clear();
    f.feed(16, 0.0, 0.0);
    assert_eq!(f.alerts(16)[0].phase, AlertPhase::Unobserved);
    f.monitor.observe(
        Some((1, 1)),
        &f.rules,
        AudioSnapshot {
            inputs: None,
            audio: &[],
            levels: &f.levels,
        },
        f.start + Duration::from_secs(17),
    );
    assert_eq!(f.alerts(17)[0].phase, AlertPhase::Unobserved);
}

#[test]
fn long_gaps_and_replayed_timestamps_cannot_complete_a_pending_alert() {
    let mut f = Fixture::new();
    for second in 0..=10 {
        f.feed(second, 0.0, 0.0);
    }
    f.feed(15, 0.0, 0.0);
    assert!(f.alerts(15).is_empty());
    for second in 16..=29 {
        f.feed(second, 0.0, 0.0);
        assert!(f.alerts(second).is_empty());
    }
    f.levels.update_at(
        vec![input_levels_from_mul("Mic".into(), &[[0.0; 3]])],
        f.start + Duration::from_secs(28),
    );
    f.tick(29);
    assert!(f.alerts(29).is_empty());
    f.feed(30, 0.0, 0.0);
    assert_eq!(f.alerts(30)[0].phase, AlertPhase::Active);
}

#[test]
fn an_audio_alert_names_the_input_not_its_place_in_the_rule_list() {
    let amy = ActionTarget {
        name: "Amy".into(),
        uuid: ObsUuid::parse("amy"),
    };
    let bob = ActionTarget {
        name: "Bob".into(),
        uuid: ObsUuid::parse("bob"),
    };
    let rule = |target: ActionTarget| AudioRule {
        target,
        enabled: true,
        silence: true,
        clipping: false,
    };
    let rules = vec![rule(bob.clone()), rule(amy.clone())];
    let inputs = vec![
        InputIdentity {
            target: bob.clone(),
            kind: "audio".into(),
        },
        InputIdentity {
            target: amy.clone(),
            kind: "audio".into(),
        },
    ];
    let audio = vec![
        observed_input("Bob", false, 1.0, 0.0).with_identity(ObsUuid::parse("bob")),
        observed_input("Amy", false, 1.0, 0.0).with_identity(ObsUuid::parse("amy")),
    ];
    let mut monitor = AudioAlerts::default();
    let start = Instant::now();
    for second in 0..=15 {
        let at = start + Duration::from_secs(second);
        let mut levels = InputLevelSnapshot::default();
        levels.update_at(
            vec![
                input_levels_from_mul("Bob".into(), &[[0.0, 0.0, 0.1]]),
                input_levels_from_mul("Amy".into(), &[[0.0, 0.0, 0.1]]),
            ],
            at,
        );
        monitor.observe(
            Some((1, 1)),
            &rules,
            AudioSnapshot {
                inputs: Some(&inputs),
                audio: &audio,
                levels: &levels,
            },
            at,
        );
    }
    let alerts = monitor.alerts(start + Duration::from_secs(15));
    assert_eq!(alerts.len(), 2);
    assert!(alerts.iter().any(|alert| alert.kind == silence(&amy)));
    assert!(alerts.iter().any(|alert| alert.kind == silence(&bob)));
}

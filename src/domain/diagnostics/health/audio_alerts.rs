//! Selected-input expectations: fresh observations are required for both failure and recovery.
use super::{audio_rule::AudioRule, sustained::Sustained, Alert, AlertKind};
use crate::domain::{
    audio::{
        input::AudioInput,
        meter::{InputLevelSnapshot, InputLevels, MeterEvidence, METER_SAMPLE_MAX_AGE},
    },
    kernel::{identity::resolve, observation::fresh_within},
    revision::Generation,
    workspace::operator_input::{resolve_input, InputIdentity},
};
use std::time::{Duration, Instant};

/// Without a new meter reading, time alone can still retire stale evidence.
const REEVALUATE_AFTER: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AudioState {
    Disabled,
    Unavailable,
    Missing,
    Monitoring,
    Muted,
}

pub(crate) struct AudioSnapshot<'a> {
    pub(crate) inputs: Option<&'a [InputIdentity]>,
    pub(crate) audio: &'a [AudioInput],
    pub(crate) levels: &'a InputLevelSnapshot,
}

#[derive(Debug, Clone)]
struct Watch {
    name: String,
    /// No other rule watches the same input; fixed while the rules stay the same.
    unique_target: bool,
    state: AudioState,
    last_meter: Option<Instant>,
    silence: Sustained,
    clipping: Sustained,
}
impl Watch {
    fn new(rule: &AudioRule, rules: &[AudioRule]) -> Self {
        let watching = rules
            .iter()
            .filter(|other| {
                rule.target
                    .matches(&other.target.name, other.target.uuid.as_deref())
            })
            .count();
        Self {
            name: rule.target.name.clone(),
            unique_target: watching == 1,
            state: AudioState::Unavailable,
            last_meter: None,
            silence: Sustained::new(METER_SAMPLE_MAX_AGE, Duration::from_secs(15)),
            clipping: Sustained::new(METER_SAMPLE_MAX_AGE, Duration::from_secs(1)),
        }
    }
    fn unavailable(&mut self, state: AudioState) {
        self.state = state;
        self.silence.unavailable();
        self.clipping.unavailable();
    }
    fn observe(
        &mut self,
        rule: &AudioRule,
        data: &AudioSnapshot<'_>,
        started: Option<Instant>,
        now: Instant,
    ) {
        match self.reading(rule, data, started, now) {
            Ok((muted, levels, at)) => self.record(rule, muted, levels, at),
            Err(state) => self.unavailable(state),
        }
    }
    /// The rule's mute state and fresh meter reading, or the state that explains
    /// why there is none. A resolved input's current name replaces the old one.
    fn reading<'a>(
        &mut self,
        rule: &AudioRule,
        data: &AudioSnapshot<'a>,
        started: Option<Instant>,
        now: Instant,
    ) -> Result<(bool, &'a InputLevels, Instant), AudioState> {
        if !rule.enabled || (!rule.silence && !rule.clipping) {
            return Err(AudioState::Disabled);
        }
        if !self.unique_target {
            return Err(AudioState::Unavailable);
        }
        let inputs = data.inputs.ok_or(AudioState::Unavailable)?;
        let input = resolve_input(inputs, &rule.target).ok_or(AudioState::Missing)?;
        if self.name != input.target.name {
            self.name.clone_from(&input.target.name);
        }
        let audio = resolve(data.audio, &input.target).unique();
        let reading = data
            .levels
            .trusted(&input.target.name, MeterEvidence::PostAndPreFader)
            .filter(|(_, at)| {
                started.is_some_and(|start| *at >= start)
                    && fresh_within(*at, now, METER_SAMPLE_MAX_AGE)
            });
        let (Some(audio), Some((levels, at))) = (audio, reading) else {
            return Err(AudioState::Unavailable);
        };
        Ok((audio.muted, levels, at))
    }
    /// A repeated receipt time is not new evidence for failure or recovery.
    fn record(&mut self, rule: &AudioRule, muted: bool, levels: &InputLevels, at: Instant) {
        if self.last_meter.is_some_and(|last| at <= last) {
            return;
        }
        self.last_meter = Some(at);
        self.state = if muted {
            AudioState::Muted
        } else {
            AudioState::Monitoring
        };
        self.silence
            .observe(Some(rule.silence && (muted || !levels.has_signal())), at);
        self.clipping.observe(
            Some(
                rule.clipping && !muted && levels.channels.iter().any(|ch| ch.input_peak_db >= 0.0),
            ),
            at,
        );
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct AudioAlerts {
    scope: Option<(u64, u64)>,
    rules: Vec<AudioRule>,
    started: Option<Instant>,
    watches: Vec<Watch>,
    /// Meter sequence and time of the last evaluation.
    evaluated: Option<(Generation, Instant)>,
}
impl AudioAlerts {
    pub(crate) fn observe(
        &mut self,
        scope: Option<(u64, u64)>,
        rules: &[AudioRule],
        data: AudioSnapshot<'_>,
        now: Instant,
    ) {
        let rules = if scope.is_some() { rules } else { &[] };
        if self.scope != scope || self.rules != rules {
            self.scope = scope;
            self.rules = rules.to_vec();
            self.started = Some(now);
            self.watches = rules.iter().map(|rule| Watch::new(rule, rules)).collect();
            self.evaluated = None;
        }
        let sequence = data.levels.sequence();
        if self.evaluated_recently(sequence, now) {
            return;
        }
        self.evaluated = Some((sequence, now));
        for (rule, watch) in rules.iter().zip(&mut self.watches) {
            watch.observe(rule, &data, self.started, now);
        }
    }
    /// The event-pump tick outpaces OBS meters, so a tick without a new
    /// reading only re-evaluates once enough time has passed to matter.
    fn evaluated_recently(&self, sequence: Generation, now: Instant) -> bool {
        self.evaluated.is_some_and(|(seen, at)| {
            seen == sequence && now.saturating_duration_since(at) < REEVALUATE_AFTER
        })
    }
    pub(crate) fn name(&self, index: usize) -> String {
        self.watches
            .get(index)
            .map(|watch| watch.name.clone())
            .unwrap_or_default()
    }
    pub(crate) fn states(&self, now: Instant) -> Vec<(String, AudioState)> {
        self.watches
            .iter()
            .map(|watch| {
                let state = if matches!(watch.state, AudioState::Monitoring | AudioState::Muted)
                    && watch
                        .last_meter
                        .is_none_or(|at| !fresh_within(at, now, METER_SAMPLE_MAX_AGE))
                {
                    AudioState::Unavailable
                } else {
                    watch.state
                };
                (watch.name.clone(), state)
            })
            .collect()
    }
    pub(super) fn alerts(&self, now: Instant) -> Vec<Alert> {
        self.watches
            .iter()
            .enumerate()
            .flat_map(|(index, watch)| {
                [
                    (AlertKind::AudioSilence(index), watch.silence.phase(now)),
                    (AlertKind::AudioClipping(index), watch.clipping.phase(now)),
                ]
            })
            .filter_map(|(kind, phase)| {
                phase.map(|phase| Alert {
                    kind,
                    phase,
                    event_id: None,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::diagnostics::health::AlertPhase;
    use crate::domain::kernel::identity::{ActionTarget, ObsUuid};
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
                kind: AlertKind::AudioSilence(0),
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
        assert_eq!(f.alerts(28)[0].kind, AlertKind::AudioClipping(0));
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
        assert_eq!(f.monitor.name(0), "Renamed");
        assert_eq!(
            f.monitor.states(f.start + Duration::from_secs(1))[0].1,
            AudioState::Monitoring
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
                .map(|alert| alert.kind)
                .collect::<Vec<_>>(),
            [AlertKind::AudioSilence(0)]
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
}

use super::*;
use crate::domain::{
    audio::{
        input::AudioInput,
        meter::{ChannelLevel, InputLevelSnapshot, InputLevels},
    },
    kernel::identity::{InputRef, ObsUuid, SceneRef},
    program::scene::Scene,
    test_support::audio::observed_input,
    workspace::operator_input::InputIdentity,
};
use std::time::{Duration, Instant};

struct Fixture {
    plan: PreflightPlan,
    scenes: Vec<Scene>,
    inputs: Vec<InputIdentity>,
    audio: Vec<AudioInput>,
    levels: InputLevelSnapshot,
    start: Instant,
}
impl Fixture {
    fn new() -> Self {
        let start = Instant::now();
        let mic = InputRef {
            name: "Mic".into(),
            uuid: ObsUuid::parse("mic-id"),
        };
        let mut fixture = Self {
            plan: PreflightPlan {
                expected_collection: "Show".into(),
                required_scenes: vec![SceneRef {
                    name: "Camera".into(),
                    uuid: ObsUuid::parse("scene-id"),
                }],
                microphone: Some(mic.clone()),
                manual_items: vec!["Guests ready".into()],
                ..Default::default()
            },
            scenes: vec![Scene {
                id: "Camera".into(),
                uuid: ObsUuid::parse("scene-id"),
            }],
            inputs: vec![InputIdentity {
                target: mic,
                kind: "audio".into(),
            }],
            audio: vec![
                observed_input("Mic", false, 1.0, 0.0).with_identity(ObsUuid::parse("mic-id"))
            ],
            levels: InputLevelSnapshot::default(),
            start,
        };
        fixture.meter(-12.0, start);
        fixture
    }
    fn meter(&mut self, peak_db: f64, at: Instant) {
        self.levels.update_at(
            vec![InputLevels {
                valid: true,
                input: self.inputs[0].target.name.clone().into(),
                channels: vec![ChannelLevel {
                    peak_db,
                    magnitude_db: peak_db,
                    input_peak_db: peak_db,
                }],
            }],
            at,
        );
    }
    fn snapshot(&self) -> PreflightSnapshot<'_> {
        PreflightSnapshot {
            connected: true,
            fresh: true,
            collection: Some("Show"),
            scenes: &self.scenes,
            inputs: Some(&self.inputs),
            audio: &self.audio,
            levels: &self.levels,
            disk: Some((2048.0, self.start)),
        }
    }
    fn review(&self) -> PreflightReview {
        PreflightReview::new(&self.plan, self.start)
    }
}
#[test]
fn requires_manual_confirmation_and_reset_requires_new_signal() {
    let fixture = Fixture::new();
    let mut review = fixture.review();
    let report = review.evaluate(&fixture.plan, fixture.snapshot(), fixture.start);
    assert_eq!(
        report.microphone,
        MicrophoneChecks::uniform(CheckStatus::Passed)
    );
    assert!(!review.ready(&report));
    review.checked[0] = true;
    assert!(review.ready(&report));
    let mut reset = PreflightReview::new(&fixture.plan, fixture.start + Duration::from_millis(1));
    let report = reset.evaluate(
        &fixture.plan,
        fixture.snapshot(),
        fixture.start + Duration::from_millis(1),
    );
    assert_eq!(report.microphone.signal, CheckStatus::Unknown);
    assert_eq!(reset.checked, [false]);
}
#[test]
fn wrong_collection_or_stale_workspace_never_checks_another_namespace() {
    let fixture = Fixture::new();
    let mut review = fixture.review();
    let mut data = fixture.snapshot();
    data.collection = Some("Other");
    let report = review.evaluate(&fixture.plan, data, fixture.start);
    assert_eq!(report.collection, CheckStatus::Failed);
    assert_eq!(report.scenes, [CheckStatus::Unknown]);
    assert_eq!(
        report.microphone,
        MicrophoneChecks::uniform(CheckStatus::Unknown)
    );
    for (connected, fresh) in [(false, true), (true, false)] {
        let mut data = fixture.snapshot();
        data.connected = connected;
        data.fresh = fresh;
        let report = review.evaluate(&fixture.plan, data, fixture.start);
        assert_eq!(report.collection, CheckStatus::Unknown);
        assert_eq!(
            report.microphone,
            MicrophoneChecks::uniform(CheckStatus::Unknown)
        );
        if !connected {
            assert_eq!(report.disk, CheckStatus::Unknown);
        }
    }
}
#[test]
fn a_plan_without_an_expected_collection_leaves_the_collection_check_unknown() {
    let mut fixture = Fixture::new();
    assert_eq!(fixture.plan.collection_expectation(), Some("Show"));
    fixture.plan.expected_collection.clear();
    assert_eq!(fixture.plan.collection_expectation(), None);
    let report = fixture
        .review()
        .evaluate(&fixture.plan, fixture.snapshot(), fixture.start);
    assert_eq!(report.collection, CheckStatus::Unknown);
}
#[test]
fn identities_survive_rename_but_not_name_reuse_or_ambiguity() {
    let mut fixture = Fixture::new();
    let mut review = fixture.review();
    fixture.scenes[0].id = "Renamed".into();
    fixture.inputs[0].target.name = "Renamed mic".into();
    fixture.audio[0].id = "Renamed mic".into();
    fixture.meter(-10.0, fixture.start);
    let report = review.evaluate(&fixture.plan, fixture.snapshot(), fixture.start);
    assert_eq!(report.scenes, [CheckStatus::Passed]);
    assert_eq!(
        report.microphone,
        MicrophoneChecks::uniform(CheckStatus::Passed)
    );
    assert_eq!(report.microphone_name.as_deref(), Some("Renamed mic"));
    fixture.scenes.push(fixture.scenes[0].clone());
    fixture.inputs.push(fixture.inputs[0].clone());
    let report = review.evaluate(&fixture.plan, fixture.snapshot(), fixture.start);
    assert_eq!(report.scenes, [CheckStatus::Unknown]);
    assert_eq!(
        report.microphone,
        MicrophoneChecks::uniform(CheckStatus::Unknown)
    );
    fixture.scenes.truncate(1);
    fixture.inputs.truncate(1);
    fixture.scenes[0].id = "Camera".into();
    fixture.scenes[0].uuid = ObsUuid::parse("replacement");
    fixture.inputs[0].target.name = "Mic".into();
    fixture.inputs[0].target.uuid = ObsUuid::parse("replacement");
    let report = review.evaluate(&fixture.plan, fixture.snapshot(), fixture.start);
    assert_eq!(report.scenes, [CheckStatus::Failed]);
    assert_eq!(report.microphone.present, CheckStatus::Failed);
}
#[test]
fn a_missing_microphone_fails_presence_but_an_ambiguous_one_stays_unknown() {
    use CheckStatus::{Failed, Unknown};
    let mut missing = Fixture::new();
    missing.inputs[0].target.uuid = ObsUuid::parse("replacement");
    let report = missing
        .review()
        .evaluate(&missing.plan, missing.snapshot(), missing.start);
    assert_eq!(
        report.microphone,
        MicrophoneChecks {
            present: Failed,
            ..MicrophoneChecks::uniform(Unknown)
        }
    );
    assert_eq!(report.microphone_name, None);

    let mut ambiguous = Fixture::new();
    ambiguous.inputs.push(ambiguous.inputs[0].clone());
    let report =
        ambiguous
            .review()
            .evaluate(&ambiguous.plan, ambiguous.snapshot(), ambiguous.start);
    assert_eq!(report.microphone, MicrophoneChecks::uniform(Unknown));
    assert_eq!(report.microphone_name, None);
}
#[test]
fn silence_mute_and_missing_audio_reads_do_not_pass() {
    let mut fixture = Fixture::new();
    let mut review = fixture.review();
    fixture.meter(f64::NEG_INFINITY, fixture.start);
    assert_eq!(
        review
            .evaluate(&fixture.plan, fixture.snapshot(), fixture.start)
            .microphone
            .signal,
        CheckStatus::Failed
    );
    fixture.meter(-10.0, fixture.start);
    fixture.audio[0].muted = true;
    let microphone = review
        .evaluate(&fixture.plan, fixture.snapshot(), fixture.start)
        .microphone;
    assert_eq!(
        (microphone.unmuted, microphone.signal),
        (CheckStatus::Failed, CheckStatus::Unknown)
    );
    fixture.audio.clear();
    let microphone = review
        .evaluate(&fixture.plan, fixture.snapshot(), fixture.start)
        .microphone;
    assert_eq!(
        (microphone.unmuted, microphone.signal),
        (CheckStatus::Unknown, CheckStatus::Unknown)
    );
    let mut data = fixture.snapshot();
    data.inputs = None;
    assert_eq!(
        review
            .evaluate(&fixture.plan, data, fixture.start)
            .microphone,
        MicrophoneChecks::uniform(CheckStatus::Unknown)
    );
}
#[test]
fn signal_latch_expires_and_needs_continuing_valid_meter_samples() {
    let mut fixture = Fixture::new();
    let mut review = fixture.review();
    review.evaluate(&fixture.plan, fixture.snapshot(), fixture.start);
    let later = fixture.start + Duration::from_secs(3);
    assert_eq!(
        review
            .evaluate(&fixture.plan, fixture.snapshot(), later)
            .microphone
            .signal,
        CheckStatus::Unknown
    );
    fixture.meter(f64::NEG_INFINITY, later);
    assert_eq!(
        review
            .evaluate(&fixture.plan, fixture.snapshot(), later)
            .microphone
            .signal,
        CheckStatus::Passed
    );
    let expired = fixture.start + Duration::from_secs(11);
    fixture.meter(f64::NEG_INFINITY, expired);
    assert_eq!(
        review
            .evaluate(&fixture.plan, fixture.snapshot(), expired)
            .microphone
            .signal,
        CheckStatus::Failed
    );
    for invalid in [f64::NAN, f64::INFINITY] {
        fixture.meter(invalid, expired);
        assert_eq!(
            review
                .evaluate(&fixture.plan, fixture.snapshot(), expired)
                .microphone
                .signal,
            CheckStatus::Unknown
        );
    }
    fixture.levels.clear();
    assert!(fixture.levels.observed_at.is_none());
    assert_eq!(
        review
            .evaluate(&fixture.plan, fixture.snapshot(), expired)
            .microphone
            .signal,
        CheckStatus::Unknown
    );
}
#[test]
fn disk_threshold_rejects_missing_stale_future_and_invalid_values() {
    let fixture = Fixture::new();
    let mut review = fixture.review();
    for (disk, expected) in [
        (None, CheckStatus::Unknown),
        (Some((0.0, fixture.start)), CheckStatus::Failed),
        (Some((1023.9, fixture.start)), CheckStatus::Failed),
        (Some((1024.0, fixture.start)), CheckStatus::Passed),
        (Some((f64::NAN, fixture.start)), CheckStatus::Unknown),
        (Some((f64::INFINITY, fixture.start)), CheckStatus::Unknown),
        (Some((-1.0, fixture.start)), CheckStatus::Unknown),
        (
            Some((2048.0, fixture.start - Duration::from_secs(6))),
            CheckStatus::Unknown,
        ),
        (
            Some((2048.0, fixture.start + Duration::from_secs(1))),
            CheckStatus::Unknown,
        ),
    ] {
        let mut data = fixture.snapshot();
        data.disk = disk;
        assert_eq!(
            review.evaluate(&fixture.plan, data, fixture.start).disk,
            expected
        );
    }
}
#[test]
fn only_explicitly_disabled_checks_are_skipped() {
    let mut fixture = Fixture::new();
    let mut review = fixture.review();
    fixture.plan.minimum_disk_mib = Some(0);
    assert_eq!(
        review
            .evaluate(&fixture.plan, fixture.snapshot(), fixture.start)
            .disk,
        CheckStatus::Unknown
    );
    fixture.plan.minimum_disk_mib = None;
    fixture.plan.check_microphone = false;
    let report = review.evaluate(&fixture.plan, fixture.snapshot(), fixture.start);
    assert_eq!(report.disk, CheckStatus::Skipped);
    assert_eq!(
        report.microphone,
        MicrophoneChecks::uniform(CheckStatus::Skipped)
    );
    fixture.plan.check_microphone = true;
    fixture.plan.microphone = None;
    assert_eq!(
        review
            .evaluate(&fixture.plan, fixture.snapshot(), fixture.start)
            .microphone,
        MicrophoneChecks::uniform(CheckStatus::Unknown)
    );
}
#[test]
fn typed_text_fits_the_caps_up_to_each_limit() {
    let at_caps = PreflightPlan {
        expected_collection: "é".repeat(PreflightPlan::COLLECTION_MAX_CHARS),
        manual_items: (0..PreflightPlan::MANUAL_ITEM_LIMIT)
            .map(|index| {
                format!(
                    "{index:0>width$}",
                    width = PreflightPlan::MANUAL_ITEM_MAX_CHARS
                )
            })
            .collect(),
        ..Default::default()
    };
    assert!(at_caps.fits_text_caps());
    assert!(PreflightPlan::default().fits_text_caps());
}
#[test]
fn typed_text_one_past_any_cap_is_refused() {
    let at_caps = PreflightPlan {
        expected_collection: "é".repeat(PreflightPlan::COLLECTION_MAX_CHARS),
        manual_items: vec!["ü".repeat(PreflightPlan::MANUAL_ITEM_MAX_CHARS)],
        ..Default::default()
    };
    let mut long_collection = at_caps.clone();
    long_collection.expected_collection.push('x');
    let mut long_item = at_caps.clone();
    long_item.manual_items[0].push('x');
    let mut many_items = at_caps;
    many_items.manual_items = (0..=PreflightPlan::MANUAL_ITEM_LIMIT)
        .map(|index| index.to_string())
        .collect();
    for refused in [long_collection, long_item, many_items] {
        assert!(!refused.fits_text_caps(), "{refused:?}");
    }
}

use super::plan::DraftError;
use super::report::SceneCheck;
use super::*;
use crate::domain::{
    audio::{
        gain::Decibels,
        input::AudioInput,
        meter::{ChannelLevel, InputLevelSnapshot, InputLevels},
    },
    diagnostics::observation::LOW_DISK_FLOOR_MIB,
    kernel::identity::{InputRef, ObsUuid, SceneRef},
    program::scene::Scene,
    test_support::audio::observed_input,
    workspace::operator_input::InputIdentity,
};
use std::time::{Duration, Instant};

const EPOCH: u64 = 1;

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
                microphone: MicrophoneExpectation::Check(mic.clone()),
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
                    peak_db: Decibels::new(peak_db),
                    magnitude_db: Decibels::new(peak_db),
                    input_peak_db: Decibels::new(peak_db),
                }],
            }],
            at,
        );
    }
    fn snapshot(&self) -> PreflightSnapshot<'_> {
        PreflightSnapshot {
            session: SessionFreshness::Current,
            collection: Some("Show"),
            scenes: &self.scenes,
            inputs: Some(&self.inputs),
            audio: &self.audio,
            levels: &self.levels,
            disk: Some(DiskSample {
                free_mib: 2048.0,
                observed_at: self.start,
            }),
        }
    }
    fn review(&self) -> PreflightReview {
        PreflightReview::new(self.plan.clone(), EPOCH, self.start)
    }
}

fn scene_statuses(report: &PreflightReport) -> Vec<CheckStatus> {
    report.scenes.iter().map(|check| check.status).collect()
}

fn disk_sample(free_mib: f64, at: Instant) -> DiskSample {
    DiskSample {
        free_mib,
        observed_at: at,
    }
}

fn draft(collection: String, items: Vec<String>) -> PreflightPlanDraft {
    PreflightPlanDraft {
        expected_collection: collection,
        required_scenes: Vec::new(),
        microphone: MicrophoneExpectation::Unset,
        disk: PreflightPlan::default().disk,
        manual_items: items,
        review_before_output: false,
    }
}

#[test]
fn requires_manual_confirmation_and_reset_requires_new_signal() {
    let fixture = Fixture::new();
    let mut review = fixture.review();
    let report = review.evaluate(fixture.snapshot(), fixture.start);
    assert_eq!(
        report.microphone,
        MicrophoneChecks::uniform(CheckStatus::Passed)
    );
    assert!(!review.ready(&report));
    review.confirm(0, true);
    assert!(review.ready(&report));
    let mut reset = PreflightReview::new(
        fixture.plan.clone(),
        EPOCH,
        fixture.start + Duration::from_millis(1),
    );
    let report = reset.evaluate(fixture.snapshot(), fixture.start + Duration::from_millis(1));
    assert_eq!(report.microphone.signal, CheckStatus::Unknown);
    assert!(reset.items().iter().all(|item| !item.is_checked()));
}
#[test]
fn wrong_collection_or_stale_workspace_never_checks_another_namespace() {
    let fixture = Fixture::new();
    let mut review = fixture.review();
    let mut data = fixture.snapshot();
    data.collection = Some("Other");
    let report = review.evaluate(data, fixture.start);
    assert_eq!(report.collection, CheckStatus::Failed);
    assert_eq!(scene_statuses(&report), [CheckStatus::Unknown]);
    assert_eq!(
        report.microphone,
        MicrophoneChecks::uniform(CheckStatus::Unknown)
    );
    for (session, disk_unknown) in [
        (SessionFreshness::Offline, true),
        (SessionFreshness::Stale, false),
    ] {
        let mut data = fixture.snapshot();
        data.session = session;
        let report = review.evaluate(data, fixture.start);
        assert_eq!(report.collection, CheckStatus::Unknown);
        assert_eq!(
            report.microphone,
            MicrophoneChecks::uniform(CheckStatus::Unknown)
        );
        if disk_unknown {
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
    let report = fixture.review().evaluate(fixture.snapshot(), fixture.start);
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
    let report = review.evaluate(fixture.snapshot(), fixture.start);
    assert_eq!(scene_statuses(&report), [CheckStatus::Passed]);
    assert_eq!(report.scenes[0].scene, fixture.plan.required_scenes[0]);
    assert_eq!(
        report.microphone,
        MicrophoneChecks::uniform(CheckStatus::Passed)
    );
    assert_eq!(report.microphone_name.as_deref(), Some("Renamed mic"));
    fixture.scenes.push(fixture.scenes[0].clone());
    fixture.inputs.push(fixture.inputs[0].clone());
    let report = review.evaluate(fixture.snapshot(), fixture.start);
    assert_eq!(scene_statuses(&report), [CheckStatus::Unknown]);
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
    let report = review.evaluate(fixture.snapshot(), fixture.start);
    assert_eq!(scene_statuses(&report), [CheckStatus::Failed]);
    assert_eq!(report.microphone.present, CheckStatus::Failed);
}
#[test]
fn a_missing_microphone_fails_presence_but_an_ambiguous_one_stays_unknown() {
    use CheckStatus::{Failed, Unknown};
    let mut missing = Fixture::new();
    missing.inputs[0].target.uuid = ObsUuid::parse("replacement");
    let report = missing.review().evaluate(missing.snapshot(), missing.start);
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
    let report = ambiguous
        .review()
        .evaluate(ambiguous.snapshot(), ambiguous.start);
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
            .evaluate(fixture.snapshot(), fixture.start)
            .microphone
            .signal,
        CheckStatus::Failed
    );
    fixture.meter(-10.0, fixture.start);
    fixture.audio[0].muted = true;
    let microphone = review
        .evaluate(fixture.snapshot(), fixture.start)
        .microphone;
    assert_eq!(
        (microphone.unmuted, microphone.signal),
        (CheckStatus::Failed, CheckStatus::Unknown)
    );
    fixture.audio.clear();
    let microphone = review
        .evaluate(fixture.snapshot(), fixture.start)
        .microphone;
    assert_eq!(
        (microphone.unmuted, microphone.signal),
        (CheckStatus::Unknown, CheckStatus::Unknown)
    );
    let mut data = fixture.snapshot();
    data.inputs = None;
    assert_eq!(
        review.evaluate(data, fixture.start).microphone,
        MicrophoneChecks::uniform(CheckStatus::Unknown)
    );
}
#[test]
fn signal_latch_expires_and_needs_continuing_valid_meter_samples() {
    let mut fixture = Fixture::new();
    let mut review = fixture.review();
    review.evaluate(fixture.snapshot(), fixture.start);
    let later = fixture.start + Duration::from_secs(3);
    assert_eq!(
        review.evaluate(fixture.snapshot(), later).microphone.signal,
        CheckStatus::Unknown
    );
    fixture.meter(f64::NEG_INFINITY, later);
    assert_eq!(
        review.evaluate(fixture.snapshot(), later).microphone.signal,
        CheckStatus::Passed
    );
    let expired = fixture.start + Duration::from_secs(11);
    fixture.meter(f64::NEG_INFINITY, expired);
    assert_eq!(
        review
            .evaluate(fixture.snapshot(), expired)
            .microphone
            .signal,
        CheckStatus::Failed
    );
    for invalid in [f64::NAN, f64::INFINITY] {
        fixture.meter(invalid, expired);
        assert_eq!(
            review
                .evaluate(fixture.snapshot(), expired)
                .microphone
                .signal,
            CheckStatus::Unknown
        );
    }
    fixture.levels.clear();
    assert!(fixture.levels.observed_at.is_none());
    assert_eq!(
        review
            .evaluate(fixture.snapshot(), expired)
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
        (Some(disk_sample(0.0, fixture.start)), CheckStatus::Failed),
        (
            Some(disk_sample(1023.9, fixture.start)),
            CheckStatus::Failed,
        ),
        (
            Some(disk_sample(1024.0, fixture.start)),
            CheckStatus::Passed,
        ),
        (
            Some(disk_sample(f64::NAN, fixture.start)),
            CheckStatus::Unknown,
        ),
        (
            Some(disk_sample(f64::INFINITY, fixture.start)),
            CheckStatus::Unknown,
        ),
        (Some(disk_sample(-1.0, fixture.start)), CheckStatus::Unknown),
        (
            Some(disk_sample(2048.0, fixture.start - Duration::from_secs(6))),
            CheckStatus::Unknown,
        ),
        (
            Some(disk_sample(2048.0, fixture.start + Duration::from_secs(1))),
            CheckStatus::Unknown,
        ),
    ] {
        let mut data = fixture.snapshot();
        data.disk = disk;
        assert_eq!(review.evaluate(data, fixture.start).disk, expected);
    }
}
#[test]
fn only_explicitly_disabled_checks_are_skipped() {
    let mut fixture = Fixture::new();
    fixture.plan.disk = DiskMinimum::Invalid;
    let mut review = fixture.review();
    assert_eq!(
        review.evaluate(fixture.snapshot(), fixture.start).disk,
        CheckStatus::Unknown
    );
    fixture.plan.disk = DiskMinimum::Skip;
    fixture.plan.microphone = MicrophoneExpectation::Skip(None);
    assert!(review.reset_unless(&fixture.plan, EPOCH, fixture.start));
    let report = review.evaluate(fixture.snapshot(), fixture.start);
    assert_eq!(report.disk, CheckStatus::Skipped);
    assert_eq!(
        report.microphone,
        MicrophoneChecks::uniform(CheckStatus::Skipped)
    );
    fixture.plan.microphone = MicrophoneExpectation::Unset;
    assert!(review.reset_unless(&fixture.plan, EPOCH, fixture.start));
    assert_eq!(
        review
            .evaluate(fixture.snapshot(), fixture.start)
            .microphone,
        MicrophoneChecks::uniform(CheckStatus::Unknown)
    );
}
#[test]
fn a_review_stays_for_the_plan_and_read_it_was_opened_for() {
    let fixture = Fixture::new();
    let mut review = fixture.review();
    review.confirm(0, true);
    review.evaluate(fixture.snapshot(), fixture.start);
    assert!(review.is_for(&fixture.plan, EPOCH));
    assert!(!review.is_for(&fixture.plan, EPOCH + 1));
    let mut other = fixture.plan.clone();
    other.disk = DiskMinimum::Skip;
    assert!(!review.is_for(&other, EPOCH));
    let report = review.evaluate(fixture.snapshot(), fixture.start);
    assert_eq!(report.disk, CheckStatus::Passed);
    assert!(review.ready(&report));
    assert!(review.reset_unless(&other, EPOCH, fixture.start));
    assert!(!review.reset_unless(&other, EPOCH, fixture.start));
    let report = review.evaluate(fixture.snapshot(), fixture.start);
    assert_eq!(report.disk, CheckStatus::Skipped);
    assert!(review.items().iter().all(|item| !item.is_checked()));
    assert!(!review.ready(&report));
    review.confirm(0, true);
    review.confirm(4, true);
    assert_eq!(
        review
            .items()
            .iter()
            .filter(|item| item.is_checked())
            .count(),
        1
    );
    assert!(review.reset_unless(
        &fixture.plan,
        EPOCH + 1,
        fixture.start + Duration::from_millis(1)
    ));
    assert_eq!(
        review
            .evaluate(fixture.snapshot(), fixture.start + Duration::from_millis(1))
            .microphone
            .signal,
        CheckStatus::Unknown
    );
}
#[test]
fn scene_results_carry_the_scene_they_check() {
    let mut fixture = Fixture::new();
    let missing = SceneRef {
        name: "Missing".into(),
        uuid: None,
    };
    fixture.plan.required_scenes.push(missing.clone());
    let report = fixture.review().evaluate(fixture.snapshot(), fixture.start);
    assert_eq!(
        report.scenes,
        vec![
            SceneCheck {
                scene: fixture.plan.required_scenes[0].clone(),
                status: CheckStatus::Passed,
            },
            SceneCheck {
                scene: missing,
                status: CheckStatus::Failed,
            },
        ]
    );
}
#[test]
fn typed_text_fits_the_caps_up_to_each_limit() {
    let at_caps = draft(
        "é".repeat(PreflightPlanDraft::COLLECTION_MAX_CHARS),
        (0..PreflightPlanDraft::MANUAL_ITEM_LIMIT)
            .map(|index| {
                format!(
                    "{index:0>width$}",
                    width = PreflightPlanDraft::MANUAL_ITEM_MAX_CHARS
                )
            })
            .collect(),
    );
    assert!(at_caps.validate().is_ok());
    assert!(draft(String::new(), Vec::new()).validate().is_ok());
}
#[test]
fn typed_text_one_past_any_cap_is_refused() {
    let at_caps = draft(
        "é".repeat(PreflightPlanDraft::COLLECTION_MAX_CHARS),
        vec!["ü".repeat(PreflightPlanDraft::MANUAL_ITEM_MAX_CHARS)],
    );
    let mut long_collection = at_caps.clone();
    long_collection.expected_collection.push('x');
    let mut long_item = at_caps;
    long_item.manual_items[0].push('x');
    let mut many_items = draft(String::new(), Vec::new());
    many_items.manual_items = (0..=PreflightPlanDraft::MANUAL_ITEM_LIMIT)
        .map(|index| index.to_string())
        .collect();
    assert_eq!(
        long_collection.validate(),
        Err(DraftError::CollectionTooLong)
    );
    assert_eq!(long_item.validate(), Err(DraftError::ManualItemTooLong));
    assert_eq!(many_items.validate(), Err(DraftError::TooManyManualItems));
}
#[test]
fn a_loaded_plan_keeps_text_the_editor_would_refuse() {
    let plan = PreflightPlan {
        expected_collection: "é".repeat(PreflightPlanDraft::COLLECTION_MAX_CHARS + 1),
        ..Default::default()
    };
    let saved = SavedPreflight {
        connection: "show".into(),
        endpoint: "obs.example:4456".parse().unwrap(),
        plan,
    };
    let parsed: SavedPreflight =
        serde_json::from_str(&serde_json::to_string(&saved).unwrap()).unwrap();
    assert_eq!(
        parsed.plan.expected_collection.chars().count(),
        PreflightPlanDraft::COLLECTION_MAX_CHARS + 1
    );
}
#[test]
fn stored_flags_round_trip_and_an_empty_object_uses_field_defaults() {
    let plan = PreflightPlan {
        microphone: MicrophoneExpectation::Skip(Some(InputRef {
            name: "Mic".into(),
            uuid: ObsUuid::parse("input-1"),
        })),
        disk: DiskMinimum::Invalid,
        ..Default::default()
    };
    let saved = SavedPreflight {
        connection: "show".into(),
        endpoint: "obs.example:4456".parse().unwrap(),
        plan: plan.clone(),
    };
    let value = serde_json::to_value(&saved).unwrap();
    assert_eq!(value["connection"], "show");
    assert_eq!(value["endpoint"], "obs.example:4456");
    assert_eq!(value["plan"]["check_microphone"], false);
    assert_eq!(value["plan"]["microphone"]["name"], "Mic");
    assert_eq!(value["plan"]["minimum_disk_mib"], 0);
    let parsed: SavedPreflight = serde_json::from_value(value).unwrap();
    assert_eq!(parsed.plan, plan);
    let omitted: PreflightPlan = serde_json::from_str("{}").unwrap();
    assert_eq!(omitted.microphone, MicrophoneExpectation::Skip(None));
    assert_eq!(omitted.disk, DiskMinimum::Skip);
    assert_eq!(
        PreflightPlan::default().microphone,
        MicrophoneExpectation::Unset
    );
    assert_eq!(
        PreflightPlan::default().minimum_disk_mib(),
        Some(LOW_DISK_FLOOR_MIB)
    );
}

#[test]
fn a_bad_endpoint_names_the_rejected_text_and_the_reason() {
    let value = serde_json::json!({
        "connection": "show",
        "endpoint": "not a host",
        "plan": {}
    });
    let error = serde_json::from_value::<SavedPreflight>(value).unwrap_err();
    let text = error.to_string();
    assert!(text.contains("not a host"), "{text}");
    assert!(text.contains("InvalidPort"), "{text}");
}

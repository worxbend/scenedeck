//! One readiness review: volatile evidence evaluated against a plan.

use super::{CheckStatus, MicrophoneChecks, PreflightPlan, PreflightReport};
use crate::domain::{
    audio::{
        input::AudioInput,
        meter::{InputLevelSnapshot, MeterEvidence},
    },
    kernel::{
        identity::{resolve, Resolution},
        observation::fresh_within,
    },
    program::scene::Scene,
    workspace::operator_input::InputIdentity,
};
use std::time::{Duration, Instant};

pub(crate) struct PreflightSnapshot<'a> {
    pub connected: bool,
    pub fresh: bool,
    pub collection: Option<&'a str>,
    pub scenes: &'a [Scene],
    pub inputs: Option<&'a [InputIdentity]>,
    pub audio: &'a [AudioInput],
    pub levels: &'a InputLevelSnapshot,
    pub disk: Option<(f64, Instant)>,
}

/// Volatile evidence for one review. Never serialize checkmarks or signal latches.
pub(crate) struct PreflightReview {
    pub checked: Vec<bool>,
    started_at: Instant,
    signal_at: Option<Instant>,
}

fn outcome(passed: bool) -> CheckStatus {
    if passed {
        CheckStatus::Passed
    } else {
        CheckStatus::Failed
    }
}

impl PreflightReview {
    pub fn new(plan: &PreflightPlan, now: Instant) -> Self {
        Self {
            checked: vec![false; plan.manual_items.len()],
            started_at: now,
            signal_at: None,
        }
    }

    pub fn evaluate(
        &mut self,
        plan: &PreflightPlan,
        data: PreflightSnapshot<'_>,
        now: Instant,
    ) -> PreflightReport {
        use CheckStatus::*;
        let collection = if !data.connected
            || !data.fresh
            || plan.expected_collection.is_empty()
            || data.collection.is_none()
        {
            Unknown
        } else {
            outcome(data.collection == Some(plan.expected_collection.as_str()))
        };
        let mut report = PreflightReport {
            collection,
            scenes: plan
                .required_scenes
                .iter()
                .map(|target| {
                    if collection != Passed {
                        return Unknown;
                    }
                    match resolve(data.scenes, target) {
                        Resolution::Unique(_) => Passed,
                        Resolution::Missing => Failed,
                        Resolution::Ambiguous => Unknown,
                    }
                })
                .collect(),
            microphone: MicrophoneChecks::uniform(Unknown),
            microphone_name: None,
            disk: match plan.minimum_disk_mib {
                None => Skipped,
                Some(minimum) => data
                    .disk
                    .filter(|(space, at)| {
                        data.connected
                            && minimum > 0
                            && space.is_finite()
                            && *space >= 0.0
                            && fresh_within(*at, now, Duration::from_secs(5))
                    })
                    .map_or(Unknown, |(space, _)| outcome(space >= minimum as f64)),
            },
        };
        if !plan.check_microphone {
            report.microphone = MicrophoneChecks::uniform(Skipped);
        } else if collection == Passed {
            if let (Some(target), Some(inputs)) = (&plan.microphone, data.inputs) {
                let resolution = resolve(inputs, target);
                if let Resolution::Unique(input) = resolution {
                    report.microphone_name = Some(input.target.name.clone());
                    report.microphone.present = Passed;
                    if let Some(input_audio) = resolve(data.audio, &input.target).unique() {
                        report.microphone.unmuted = outcome(!input_audio.muted);
                        if !input_audio.muted {
                            if let Some((levels, at)) = data
                                .levels
                                .trusted(&input.target.name, MeterEvidence::PostFader)
                                .filter(|(_, at)| {
                                    *at >= self.started_at
                                        && fresh_within(*at, now, Duration::from_secs(2))
                                })
                            {
                                if levels.has_signal() {
                                    self.signal_at = Some(at);
                                }
                                report.microphone.signal =
                                    outcome(self.signal_at.is_some_and(|at| {
                                        fresh_within(at, now, Duration::from_secs(10))
                                    }));
                            }
                        }
                    }
                } else if matches!(resolution, Resolution::Missing) {
                    report.microphone.present = Failed;
                }
            }
        }
        if report.microphone.unmuted != Passed {
            self.signal_at = None;
        }
        report
    }

    pub fn ready(&self, report: &PreflightReport) -> bool {
        std::iter::once(&report.collection)
            .chain(&report.scenes)
            .chain(report.microphone.iter())
            .chain(std::iter::once(&report.disk))
            .all(|status| matches!(status, CheckStatus::Passed | CheckStatus::Skipped))
            && self.checked.iter().all(|checked| *checked)
    }
}

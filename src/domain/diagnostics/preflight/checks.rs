//! The individual preflight checks, each a pure reading of one snapshot.

use super::{CheckStatus, MicrophoneChecks, PreflightPlan, PreflightSnapshot};
use crate::domain::{
    audio::meter::{InputLevelSnapshot, MeterEvidence},
    kernel::{
        identity::{resolve, Resolution},
        observation::fresh_within,
    },
    program::scene::Scene,
    workspace::operator_action::ActionTarget,
};
use std::time::{Duration, Instant};

/// Oldest recording-space reading the disk check accepts.
const DISK_SAMPLE_AGE: Duration = Duration::from_secs(5);
/// Oldest meter reading the signal check accepts.
const METER_SAMPLE_AGE: Duration = Duration::from_secs(2);

pub(super) fn outcome(passed: bool) -> CheckStatus {
    if passed {
        CheckStatus::Passed
    } else {
        CheckStatus::Failed
    }
}

/// Whether OBS has the planned scene collection open. Unknown until a
/// connected, fresh snapshot names the active collection.
pub(super) fn collection(plan: &PreflightPlan, data: &PreflightSnapshot<'_>) -> CheckStatus {
    if !data.connected || !data.fresh || plan.expected_collection.is_empty() {
        return CheckStatus::Unknown;
    }
    data.collection.map_or(CheckStatus::Unknown, |active| {
        outcome(active == plan.expected_collection)
    })
}

/// Each required scene, looked up only once the planned collection is open.
pub(super) fn scenes(
    required: &[ActionTarget],
    scenes: &[Scene],
    collection: CheckStatus,
) -> Vec<CheckStatus> {
    required
        .iter()
        .map(|target| {
            if collection != CheckStatus::Passed {
                return CheckStatus::Unknown;
            }
            match resolve(scenes, target) {
                Resolution::Unique(_) => CheckStatus::Passed,
                Resolution::Missing => CheckStatus::Failed,
                Resolution::Ambiguous => CheckStatus::Unknown,
            }
        })
        .collect()
}

/// Recording space against the plan's minimum. No minimum skips the check;
/// a zero minimum is invalid and stays unknown.
pub(super) fn disk(
    minimum: Option<u64>,
    data: &PreflightSnapshot<'_>,
    now: Instant,
) -> CheckStatus {
    let Some(minimum) = minimum else {
        return CheckStatus::Skipped;
    };
    data.disk
        .filter(|(space, at)| {
            data.connected
                && minimum > 0
                && space.is_finite()
                && *space >= 0.0
                && fresh_within(*at, now, DISK_SAMPLE_AGE)
        })
        .map_or(CheckStatus::Unknown, |(space, _)| {
            outcome(space >= minimum as f64)
        })
}

/// One trusted meter reading of the unmuted microphone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SignalSample {
    /// Signal above the floor, received at this time.
    Heard(Instant),
    Quiet,
}

/// What one snapshot shows about the planned microphone.
pub(super) struct MicrophoneFinding {
    /// The signal check is still unknown or skipped: the review settles it
    /// from `sample` and its signal latch.
    pub(super) checks: MicrophoneChecks,
    pub(super) name: Option<String>,
    pub(super) sample: Option<SignalSample>,
}

impl MicrophoneFinding {
    /// A finding with no resolved microphone behind it.
    pub(super) const fn unresolved(checks: MicrophoneChecks) -> Self {
        Self {
            checks,
            name: None,
            sample: None,
        }
    }
}

/// Find the planned microphone and sample its meter.
///
/// `target` is `None` when the plan names no microphone or the planned
/// collection is not confirmed open; every check is then unknown. Meter
/// readings received before `since` never count.
pub(super) fn microphone(
    target: Option<&ActionTarget>,
    data: &PreflightSnapshot<'_>,
    since: Instant,
    now: Instant,
) -> MicrophoneFinding {
    let unknown = MicrophoneChecks::uniform(CheckStatus::Unknown);
    let (Some(target), Some(inputs)) = (target, data.inputs) else {
        return MicrophoneFinding::unresolved(unknown);
    };
    let input = match resolve(inputs, target) {
        Resolution::Unique(input) => input,
        Resolution::Missing => {
            return MicrophoneFinding::unresolved(MicrophoneChecks {
                present: CheckStatus::Failed,
                ..unknown
            })
        }
        Resolution::Ambiguous => return MicrophoneFinding::unresolved(unknown),
    };
    let mut found = MicrophoneFinding {
        checks: MicrophoneChecks {
            present: CheckStatus::Passed,
            ..unknown
        },
        name: Some(input.target.name.clone()),
        sample: None,
    };
    let Some(audio) = resolve(data.audio, &input.target).unique() else {
        return found;
    };
    found.checks.unmuted = outcome(!audio.muted);
    if !audio.muted {
        found.sample = signal_sample(&input.target.name, data.levels, since, now);
    }
    found
}

fn signal_sample(
    input: &str,
    levels: &InputLevelSnapshot,
    since: Instant,
    now: Instant,
) -> Option<SignalSample> {
    levels
        .trusted(input, MeterEvidence::PostFader)
        .filter(|(_, at)| *at >= since && fresh_within(*at, now, METER_SAMPLE_AGE))
        .map(|(reading, at)| {
            if reading.has_signal() {
                SignalSample::Heard(at)
            } else {
                SignalSample::Quiet
            }
        })
}

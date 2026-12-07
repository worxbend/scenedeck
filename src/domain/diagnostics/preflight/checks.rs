//! The individual preflight checks, each a pure reading of one snapshot.

use super::{
    plan::DiskMinimum, report::SceneCheck, CheckStatus, MicrophoneChecks, PreflightPlan,
    PreflightSnapshot,
};
use crate::domain::{
    audio::meter::{InputLevelSnapshot, MeterEvidence, METER_SAMPLE_MAX_AGE},
    diagnostics::observation::{usable_free_mib, STATS_SAMPLE_MAX_AGE},
    kernel::{
        identity::{resolve, InputRef, Resolution, SceneRef},
        observation::fresh_within,
    },
    program::scene::Scene,
};
use std::time::Instant;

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
    match (plan.collection_expectation(), data.collection) {
        (Some(expected), Some(active)) if data.session.current() => outcome(active == expected),
        _ => CheckStatus::Unknown,
    }
}

/// Each required scene, looked up only once the planned collection is open.
pub(super) fn scenes(
    required: &[SceneRef],
    scenes: &[Scene],
    collection: CheckStatus,
) -> Vec<SceneCheck> {
    required
        .iter()
        .map(|target| SceneCheck {
            scene: target.clone(),
            status: scene_status(target, scenes, collection),
        })
        .collect()
}

fn scene_status(target: &SceneRef, scenes: &[Scene], collection: CheckStatus) -> CheckStatus {
    if collection != CheckStatus::Passed {
        return CheckStatus::Unknown;
    }
    match resolve(scenes, target) {
        Resolution::Unique(_) => CheckStatus::Passed,
        Resolution::Missing => CheckStatus::Failed,
        Resolution::Ambiguous => CheckStatus::Unknown,
    }
}

/// Recording space against the plan's minimum. No minimum skips the check;
/// a zero minimum is invalid and stays unknown.
pub(super) fn disk(
    minimum: DiskMinimum,
    data: &PreflightSnapshot<'_>,
    now: Instant,
) -> CheckStatus {
    let DiskMinimum::AtLeast(minimum) = minimum else {
        return if matches!(minimum, DiskMinimum::Skip) {
            CheckStatus::Skipped
        } else {
            CheckStatus::Unknown
        };
    };
    let Some(sample) = data.disk else {
        return CheckStatus::Unknown;
    };
    let Some(free_mib) = usable_free_mib(sample.free_mib) else {
        return CheckStatus::Unknown;
    };
    if !data.session.connected() || !fresh_within(sample.observed_at, now, STATS_SAMPLE_MAX_AGE) {
        return CheckStatus::Unknown;
    }
    outcome(free_mib >= minimum.get() as f64)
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
    target: Option<&InputRef>,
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

/// The meter sample for a microphone whose other checks are already known.
pub(super) fn meter_signal(
    name: Option<&str>,
    unmuted: CheckStatus,
    levels: &InputLevelSnapshot,
    since: Instant,
    now: Instant,
) -> Option<SignalSample> {
    if unmuted != CheckStatus::Passed {
        return None;
    }
    signal_sample(name?, levels, since, now)
}

fn signal_sample(
    input: &str,
    levels: &InputLevelSnapshot,
    since: Instant,
    now: Instant,
) -> Option<SignalSample> {
    levels
        .trusted(input, MeterEvidence::PostFader)
        .filter(|(_, at)| *at >= since && fresh_within(*at, now, METER_SAMPLE_MAX_AGE))
        .map(|(reading, at)| {
            if reading.has_signal() {
                SignalSample::Heard(at)
            } else {
                SignalSample::Quiet
            }
        })
}

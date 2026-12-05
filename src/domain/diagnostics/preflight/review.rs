//! One readiness review: volatile evidence evaluated against a plan.

use super::{
    checks::{self, outcome, MicrophoneFinding, SignalSample},
    CheckStatus, MicrophoneChecks, PreflightPlan, PreflightReport,
};
use crate::domain::{
    audio::{input::AudioInput, meter::InputLevelSnapshot},
    kernel::observation::fresh_within,
    program::scene::Scene,
    workspace::operator_input::InputIdentity,
};
use std::time::{Duration, Instant};

/// How long a heard signal keeps the check passing while trusted meter
/// readings keep arriving. A gap longer than
/// [`METER_SAMPLE_MAX_AGE`](crate::domain::audio::meter::METER_SAMPLE_MAX_AGE)
/// makes the check Unknown, and the latch survives the gap while the
/// microphone stays unmuted.
const SIGNAL_HOLD: Duration = Duration::from_secs(10);

pub(crate) struct PreflightSnapshot<'a> {
    pub(crate) connected: bool,
    pub(crate) fresh: bool,
    pub(crate) collection: Option<&'a str>,
    pub(crate) scenes: &'a [Scene],
    pub(crate) inputs: Option<&'a [InputIdentity]>,
    pub(crate) audio: &'a [AudioInput],
    pub(crate) levels: &'a InputLevelSnapshot,
    pub(crate) disk: Option<(f64, Instant)>,
}

/// Volatile evidence for one review. Never serialize checkmarks or signal latches.
pub(crate) struct PreflightReview {
    pub(crate) checked: Vec<bool>,
    started_at: Instant,
    signal_at: Option<Instant>,
}

impl PreflightReview {
    pub(crate) fn new(plan: &PreflightPlan, now: Instant) -> Self {
        Self {
            checked: vec![false; plan.manual_items.len()],
            started_at: now,
            signal_at: None,
        }
    }

    pub(crate) fn evaluate(
        &mut self,
        plan: &PreflightPlan,
        data: PreflightSnapshot<'_>,
        now: Instant,
    ) -> PreflightReport {
        let collection = checks::collection(plan, &data);
        let microphone = if plan.check_microphone {
            let target = plan
                .microphone
                .as_ref()
                .filter(|_| collection == CheckStatus::Passed);
            checks::microphone(target, &data, self.started_at, now)
        } else {
            MicrophoneFinding::unresolved(MicrophoneChecks::uniform(CheckStatus::Skipped))
        };
        self.record_signal(&microphone);
        PreflightReport {
            collection,
            scenes: checks::scenes(&plan.required_scenes, data.scenes, collection),
            microphone: MicrophoneChecks {
                signal: self.signal(&microphone, now),
                ..microphone.checks
            },
            microphone_name: microphone.name,
            disk: checks::disk(plan.minimum_disk_mib, &data, now),
        }
    }

    /// Latch the newest heard signal, and forget it once the microphone is
    /// not confirmed unmuted.
    fn record_signal(&mut self, microphone: &MicrophoneFinding) {
        if microphone.checks.unmuted != CheckStatus::Passed {
            self.signal_at = None;
        } else if let Some(SignalSample::Heard(at)) = microphone.sample {
            self.signal_at = Some(at);
        }
    }

    /// A trusted meter reading settles the signal check from the latch;
    /// without one it stays as the finding left it. The latch only counts
    /// while those readings keep arriving.
    fn signal(&self, microphone: &MicrophoneFinding, now: Instant) -> CheckStatus {
        match microphone.sample {
            Some(_) => outcome(
                self.signal_at
                    .is_some_and(|at| fresh_within(at, now, SIGNAL_HOLD)),
            ),
            None => microphone.checks.signal,
        }
    }

    pub(crate) fn ready(&self, report: &PreflightReport) -> bool {
        std::iter::once(&report.collection)
            .chain(&report.scenes)
            .chain(report.microphone.iter())
            .chain(std::iter::once(&report.disk))
            .all(|status| matches!(status, CheckStatus::Passed | CheckStatus::Skipped))
            && self.checked.iter().all(|checked| *checked)
    }
}

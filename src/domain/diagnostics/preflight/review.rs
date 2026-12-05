//! One readiness review: volatile evidence evaluated against a plan.

use super::{
    checks::{self, outcome, MicrophoneFinding, SignalSample},
    CheckStatus, MicrophoneChecks, MicrophoneExpectation, PreflightPlan, PreflightReport,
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

/// Whether the connected read is fresh enough to judge a plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SessionFreshness {
    /// No session, so no check may read another collection's data.
    Offline,
    /// Connected, but the operating read is too old to trust.
    Stale,
    /// Connected, and the operating read is fresh.
    Current,
}

impl SessionFreshness {
    pub(crate) const fn connected(self) -> bool {
        !matches!(self, Self::Offline)
    }

    pub(crate) const fn current(self) -> bool {
        matches!(self, Self::Current)
    }
}

/// One free-space sample and when OBS reported it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct DiskSample {
    pub(crate) free_mib: f64,
    pub(crate) observed_at: Instant,
}

pub(crate) struct PreflightSnapshot<'a> {
    pub(crate) session: SessionFreshness,
    pub(crate) collection: Option<&'a str>,
    pub(crate) scenes: &'a [Scene],
    pub(crate) inputs: Option<&'a [InputIdentity]>,
    pub(crate) audio: &'a [AudioInput],
    pub(crate) levels: &'a InputLevelSnapshot,
    pub(crate) disk: Option<DiskSample>,
}

/// One manual row and whether the operator confirmed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ManualItem {
    label: String,
    checked: bool,
}

impl ManualItem {
    #[cfg(test)]
    pub(super) fn is_checked(&self) -> bool {
        self.checked
    }
}

/// Volatile evidence for one review. Never serialize checkmarks or signal latches.
///
/// The review keeps the plan and the operating-read token it was opened for.
/// [`PreflightReview::reset_unless`] is the one place a different plan or a
/// new read clears the checkmarks and the signal latch.
pub(crate) struct PreflightReview {
    plan: PreflightPlan,
    epoch: u64,
    items: Vec<ManualItem>,
    started_at: Instant,
    signal_at: Option<Instant>,
}

impl PreflightReview {
    pub(crate) fn new(plan: PreflightPlan, epoch: u64, now: Instant) -> Self {
        let items = plan
            .manual_items
            .iter()
            .map(|label| ManualItem {
                label: label.clone(),
                checked: false,
            })
            .collect();
        Self {
            plan,
            epoch,
            items,
            started_at: now,
            signal_at: None,
        }
    }

    /// Whether this review was opened for `plan` and the operating read `epoch`.
    pub(crate) fn is_for(&self, plan: &PreflightPlan, epoch: u64) -> bool {
        self.epoch == epoch && &self.plan == plan
    }

    /// Start over when this review was opened for a different plan or read.
    ///
    /// Checkmarks and the signal latch clear, and the signal check waits for
    /// a sample taken after `now`. Returns whether the review started over.
    #[must_use = "a restarted review has new manual rows"]
    pub(crate) fn reset_unless(&mut self, plan: &PreflightPlan, epoch: u64, now: Instant) -> bool {
        if self.is_for(plan, epoch) {
            return false;
        }
        *self = Self::new(plan.clone(), epoch, now);
        true
    }

    #[cfg(test)]
    pub(super) fn items(&self) -> &[ManualItem] {
        &self.items
    }

    /// Record the operator's confirmation. An index past the rows is ignored.
    pub(crate) fn confirm(&mut self, index: usize, checked: bool) {
        if let Some(item) = self.items.get_mut(index) {
            item.checked = checked;
        }
    }

    pub(crate) fn evaluate(
        &mut self,
        data: PreflightSnapshot<'_>,
        now: Instant,
    ) -> PreflightReport {
        let collection = checks::collection(&self.plan, &data);
        let microphone = match &self.plan.microphone {
            MicrophoneExpectation::Skip(_) => {
                MicrophoneFinding::unresolved(MicrophoneChecks::uniform(CheckStatus::Skipped))
            }
            expectation => {
                let target = expectation
                    .target()
                    .filter(|_| collection == CheckStatus::Passed);
                checks::microphone(target, &data, self.started_at, now)
            }
        };
        self.record_signal(&microphone);
        PreflightReport {
            collection,
            scenes: checks::scenes(&self.plan.required_scenes, data.scenes, collection),
            microphone: MicrophoneChecks {
                signal: self.signal(&microphone, now),
                ..microphone.checks
            },
            microphone_name: microphone.name,
            disk: checks::disk(self.plan.disk, &data, now),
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
            .chain(report.scenes.iter().map(|scene| &scene.status))
            .chain(report.microphone.iter())
            .chain(std::iter::once(&report.disk))
            .all(|status| matches!(status, CheckStatus::Passed | CheckStatus::Skipped))
            && self.items.iter().all(|item| item.checked)
    }
}

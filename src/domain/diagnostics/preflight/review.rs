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
use std::hash::{Hash, Hasher};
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
struct SceneHold {
    collection: CheckStatus,
    stamp: u64,
    checks: Vec<super::report::SceneCheck>,
}

struct MicrophoneHold {
    collection: CheckStatus,
    inputs: u64,
    audio: u64,
    checks: MicrophoneChecks,
    name: Option<String>,
}

pub(crate) struct PreflightReview {
    plan: PreflightPlan,
    epoch: u64,
    items: Vec<ManualItem>,
    started_at: Instant,
    signal_at: Option<Instant>,
    scenes_held: Option<SceneHold>,
    microphone_held: Option<MicrophoneHold>,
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
            scenes_held: None,
            microphone_held: None,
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
        let microphone = if matches!(self.plan.microphone, MicrophoneExpectation::Skip(_)) {
            MicrophoneFinding::unresolved(MicrophoneChecks::uniform(CheckStatus::Skipped))
        } else {
            self.microphone_finding(collection, &data, now)
        };
        self.record_signal(&microphone);
        PreflightReport {
            collection,
            scenes: self.scene_checks(collection, data.scenes),
            microphone: MicrophoneChecks {
                signal: self.signal(&microphone, now),
                ..microphone.checks
            },
            microphone_name: microphone.name,
            disk: checks::disk(self.plan.disk, &data, now),
        }
    }

    fn scene_checks(
        &mut self,
        collection: CheckStatus,
        scenes: &[Scene],
    ) -> Vec<super::report::SceneCheck> {
        let stamp = stamp_scenes(scenes);
        if let Some(held) = &self.scenes_held {
            if held.collection == collection && held.stamp == stamp {
                return held.checks.clone();
            }
        }
        let checks = checks::scenes(&self.plan.required_scenes, scenes, collection);
        self.scenes_held = Some(SceneHold {
            collection,
            stamp,
            checks: checks.clone(),
        });
        checks
    }

    fn microphone_finding(
        &mut self,
        collection: CheckStatus,
        data: &PreflightSnapshot<'_>,
        now: Instant,
    ) -> MicrophoneFinding {
        let inputs = stamp_inputs(data.inputs);
        let audio = stamp_audio(data.audio);
        if let Some(held) = &self.microphone_held {
            if held.collection == collection && held.inputs == inputs && held.audio == audio {
                let sample = checks::meter_signal(
                    held.name.as_deref(),
                    held.checks.unmuted,
                    data.levels,
                    self.started_at,
                    now,
                );
                return MicrophoneFinding {
                    checks: held.checks,
                    name: held.name.clone(),
                    sample,
                };
            }
        }
        let finding = {
            let target = self
                .plan
                .microphone
                .target()
                .filter(|_| collection == CheckStatus::Passed);
            checks::microphone(target, data, self.started_at, now)
        };
        self.microphone_held = Some(MicrophoneHold {
            collection,
            inputs,
            audio,
            checks: finding.checks,
            name: finding.name.clone(),
        });
        finding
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

fn stamp_scenes(scenes: &[Scene]) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    scenes.len().hash(&mut hasher);
    for scene in scenes {
        scene.id.hash(&mut hasher);
        scene.uuid.hash(&mut hasher);
    }
    hasher.finish()
}

fn stamp_inputs(inputs: Option<&[InputIdentity]>) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    match inputs {
        None => false.hash(&mut hasher),
        Some(inputs) => {
            true.hash(&mut hasher);
            inputs.len().hash(&mut hasher);
            for input in inputs {
                input.target.name.hash(&mut hasher);
                input.target.uuid.hash(&mut hasher);
            }
        }
    }
    hasher.finish()
}

fn stamp_audio(audio: &[AudioInput]) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    audio.len().hash(&mut hasher);
    for input in audio {
        input.id.hash(&mut hasher);
        input.uuid.hash(&mut hasher);
        input.muted.hash(&mut hasher);
    }
    hasher.finish()
}

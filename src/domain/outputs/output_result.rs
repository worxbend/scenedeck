//! Bounded output evidence. An OBS observation is never assigned to a requester.

use crate::domain::kernel::scope::ProductionScope;
use crate::domain::kernel::string_enum::string_enum;
use crate::infra::clock::Now;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

const LIMIT: usize = 24;
const CONFIRMATION_TIMEOUT: Duration = Duration::from_secs(30);

string_enum! {
    /// The output command a result records.
    pub(crate) enum OutputResultKind {
        ReplaySave => "replay_save",
        RecordingStop => "recording_stop",
        RecordingSplit => "recording_split",
        RecordingChapter => "recording_chapter",
    }
}
string_enum! {
    /// How far OBS has confirmed an output result.
    pub(crate) enum OutputResultStatus {
        Requested => "requested",
        Acknowledged => "acknowledged",
        Observed => "observed",
        Failed => "failed",
        Unconfirmed => "unconfirmed",
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct OutputResult {
    pub(crate) id: u64,
    pub(crate) kind: OutputResultKind,
    pub(crate) scope: ProductionScope,
    pub(crate) status: OutputResultStatus,
    pub(crate) requested_unix_ms: u64,
    pub(crate) updated_unix_ms: u64,
    pub(crate) path: Option<String>,
    pub(crate) detail: Option<String>,
}
/// One result plus the monotonic deadline OBS has to confirm it by.
///
/// The deadline stays out of `OutputResult`, which session reports persist:
/// an `Instant` means nothing outside this process.
#[derive(Debug, Clone)]
struct TrackedResult {
    result: OutputResult,
    confirm_by: Option<Instant>,
}
#[derive(Debug, Clone, Default)]
pub(crate) struct OutputResults {
    next_id: u64,
    entries: VecDeque<TrackedResult>,
}
impl OutputResults {
    pub(crate) fn entries(&self) -> impl DoubleEndedIterator<Item = &OutputResult> {
        self.entries.iter().map(|tracked| &tracked.result)
    }
    /// Records a request that turns Unconfirmed when OBS has not confirmed
    /// it `CONFIRMATION_TIMEOUT` later on the monotonic clock.
    pub(crate) fn request(
        &mut self,
        kind: OutputResultKind,
        scope: ProductionScope,
        now: Now,
    ) -> u64 {
        let result = self.next_result(kind, scope, OutputResultStatus::Requested, now.unix_ms);
        self.push(result, Some(now.instant + CONFIRMATION_TIMEOUT))
    }
    pub(crate) fn acknowledge(&mut self, id: u64, now_ms: u64) {
        if let Some(entry) = self.result_mut(id) {
            if entry.status == OutputResultStatus::Requested {
                entry.status = OutputResultStatus::Acknowledged;
                entry.updated_unix_ms = now_ms;
            }
        }
    }
    pub(crate) fn fail(&mut self, id: u64, detail: String, now_ms: u64) {
        if let Some(entry) = self.result_mut(id) {
            if matches!(
                entry.status,
                OutputResultStatus::Requested | OutputResultStatus::Acknowledged
            ) {
                entry.status = OutputResultStatus::Failed;
                entry.detail = Some(detail);
                entry.updated_unix_ms = now_ms;
            }
        }
    }
    pub(crate) fn observe(
        &mut self,
        kind: OutputResultKind,
        scope: ProductionScope,
        path: Option<String>,
        now_ms: u64,
    ) -> u64 {
        let mut result = self.next_result(kind, scope, OutputResultStatus::Observed, now_ms);
        result.path = path;
        self.push(result, None)
    }
    /// Marks every pending request past its deadline Unconfirmed and reports
    /// whether any changed. Wall-clock steps move neither deadline nor age.
    pub(crate) fn expire(&mut self, now: Now) -> bool {
        let mut changed = false;
        for tracked in &mut self.entries {
            let entry = &mut tracked.result;
            if matches!(
                entry.status,
                OutputResultStatus::Requested | OutputResultStatus::Acknowledged
            ) && tracked
                .confirm_by
                .is_some_and(|deadline| deadline <= now.instant)
            {
                changed = true;
                entry.status = OutputResultStatus::Unconfirmed;
                entry.updated_unix_ms = now.unix_ms;
            }
        }
        changed
    }
    pub(crate) fn invalidate(&mut self, now_ms: u64) {
        for TrackedResult { result: entry, .. } in &mut self.entries {
            if matches!(
                entry.status,
                OutputResultStatus::Requested | OutputResultStatus::Acknowledged
            ) {
                entry.status = OutputResultStatus::Unconfirmed;
                entry.updated_unix_ms = now_ms;
            }
        }
    }
    fn result_mut(&mut self, id: u64) -> Option<&mut OutputResult> {
        self.entries
            .iter_mut()
            .map(|tracked| &mut tracked.result)
            .find(|entry| entry.id == id)
    }
    fn next_result(
        &mut self,
        kind: OutputResultKind,
        scope: ProductionScope,
        status: OutputResultStatus,
        now_ms: u64,
    ) -> OutputResult {
        self.next_id = self.next_id.wrapping_add(1);
        OutputResult {
            id: self.next_id,
            kind,
            scope,
            status,
            requested_unix_ms: now_ms,
            updated_unix_ms: now_ms,
            path: None,
            detail: None,
        }
    }
    fn push(&mut self, result: OutputResult, confirm_by: Option<Instant>) -> u64 {
        let id = result.id;
        self.entries.push_back(TrackedResult { result, confirm_by });
        while self.entries.len() > LIMIT {
            self.entries.pop_front();
        }
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn observation_before_ack_is_preserved_without_false_request_correlation() {
        let mut results = OutputResults::default();
        let request = results.request(
            OutputResultKind::ReplaySave,
            ProductionScope::default(),
            Now::fixture(1),
        );
        let observed = results.observe(
            OutputResultKind::ReplaySave,
            ProductionScope::default(),
            Some("/obs/replay.mkv".into()),
            2,
        );
        results.acknowledge(request, 3);
        let entries: Vec<_> = results.entries().collect();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].status, OutputResultStatus::Acknowledged);
        assert_eq!(entries[1].id, observed);
        assert_eq!(entries[1].status, OutputResultStatus::Observed);
        assert_eq!(entries[1].path.as_deref(), Some("/obs/replay.mkv"));
    }
    #[test]
    fn external_observations_and_same_paths_remain_independent_evidence() {
        let mut results = OutputResults::default();
        for time in 1..=2 {
            results.observe(
                OutputResultKind::ReplaySave,
                ProductionScope::default(),
                Some("same.mkv".into()),
                time,
            );
        }
        assert_eq!(results.entries().count(), 2);
    }
    #[test]
    fn timeout_and_scope_loss_never_invent_saved_results() {
        let mut results = OutputResults::default();
        let first = results.request(
            OutputResultKind::ReplaySave,
            ProductionScope::default(),
            Now::fixture(10),
        );
        results.acknowledge(first, 20);
        results.expire(Now::fixture(30_010));
        let second = results.request(
            OutputResultKind::RecordingChapter,
            ProductionScope::default(),
            Now::fixture(30_011),
        );
        results.invalidate(30_012);
        results.acknowledge(second, 30_013);
        assert!(results
            .entries()
            .all(|entry| entry.status == OutputResultStatus::Unconfirmed && entry.path.is_none()));
    }
    #[test]
    fn failed_request_retains_error_and_history_is_bounded() {
        let mut results = OutputResults::default();
        let id = results.request(
            OutputResultKind::RecordingSplit,
            ProductionScope::default(),
            Now::fixture(1),
        );
        results.fail(id, "Unsupported format".into(), 2);
        assert_eq!(
            results.entries().next().unwrap().detail.as_deref(),
            Some("Unsupported format")
        );
        for time in 3..100 {
            results.observe(
                OutputResultKind::RecordingStop,
                ProductionScope::default(),
                None,
                time,
            );
        }
        assert_eq!(results.entries().count(), LIMIT);
    }

    fn status_of(results: &OutputResults, id: u64) -> OutputResultStatus {
        results
            .entries()
            .find(|entry| entry.id == id)
            .map(|entry| entry.status)
            .expect("result is retained")
    }

    #[test]
    fn confirmation_expires_on_monotonic_time_when_the_wall_clock_steps_back() {
        let requested = Now::fixture(3_600_000);
        let mut results = OutputResults::default();
        let id = results.request(
            OutputResultKind::ReplaySave,
            ProductionScope::default(),
            requested,
        );
        results.acknowledge(id, requested.unix_ms);
        let stepped_back = Now {
            instant: requested.instant + CONFIRMATION_TIMEOUT,
            unix_ms: 0,
        };

        assert!(results.expire(stepped_back));

        let entry = results.entries().next().expect("result is retained");
        assert_eq!(entry.status, OutputResultStatus::Unconfirmed);
        assert_eq!(entry.updated_unix_ms, 0);
    }

    #[test]
    fn confirmation_stays_pending_when_the_wall_clock_jumps_forward() {
        let requested = Now::fixture(0);
        let mut results = OutputResults::default();
        let id = results.request(
            OutputResultKind::RecordingChapter,
            ProductionScope::default(),
            requested,
        );
        let jumped_forward = Now {
            instant: requested.instant + Duration::from_secs(1),
            unix_ms: 60 * 60 * 1000,
        };

        assert!(!results.expire(jumped_forward));

        assert_eq!(status_of(&results, id), OutputResultStatus::Requested);
    }

    #[test]
    fn confirmation_deadline_is_exactly_the_timeout_after_the_request() {
        let requested = Now::fixture(0);
        let mut results = OutputResults::default();
        let id = results.request(
            OutputResultKind::RecordingSplit,
            ProductionScope::default(),
            requested,
        );
        let just_before = Now {
            instant: requested.instant + CONFIRMATION_TIMEOUT - Duration::from_millis(1),
            unix_ms: requested.unix_ms,
        };
        let at_deadline = Now {
            instant: requested.instant + CONFIRMATION_TIMEOUT,
            unix_ms: requested.unix_ms,
        };

        assert!(!results.expire(just_before));
        assert_eq!(status_of(&results, id), OutputResultStatus::Requested);
        assert!(results.expire(at_deadline));
        assert_eq!(status_of(&results, id), OutputResultStatus::Unconfirmed);
    }

    #[test]
    fn observed_results_never_expire() {
        let observed_at = Now::fixture(0);
        let mut results = OutputResults::default();
        let id = results.observe(
            OutputResultKind::ReplaySave,
            ProductionScope::default(),
            Some("replay.mkv".into()),
            observed_at.unix_ms,
        );
        let much_later = Now {
            instant: observed_at.instant + CONFIRMATION_TIMEOUT * 10,
            unix_ms: observed_at.unix_ms,
        };

        assert!(!results.expire(much_later));

        assert_eq!(status_of(&results, id), OutputResultStatus::Observed);
    }
}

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
impl OutputResultStatus {
    /// Whether OBS may still acknowledge or fail the request.
    pub(crate) const fn is_pending(self) -> bool {
        matches!(self, Self::Requested | Self::Acknowledged)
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
impl OutputResult {
    /// Stops waiting for OBS: the request's outcome is no longer knowable.
    pub(crate) fn mark_unconfirmed(&mut self, now_ms: u64) {
        self.status = OutputResultStatus::Unconfirmed;
        self.updated_unix_ms = now_ms;
    }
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
        if let Some(entry) = self.pending_mut(id) {
            if entry.status == OutputResultStatus::Requested {
                entry.status = OutputResultStatus::Acknowledged;
                entry.updated_unix_ms = now_ms;
            }
        }
    }
    pub(crate) fn fail(&mut self, id: u64, detail: String, now_ms: u64) {
        if let Some(entry) = self.pending_mut(id) {
            entry.status = OutputResultStatus::Failed;
            entry.detail = Some(detail);
            entry.updated_unix_ms = now_ms;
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
            if tracked.result.status.is_pending()
                && tracked
                    .confirm_by
                    .is_some_and(|deadline| deadline <= now.instant)
            {
                changed = true;
                tracked.result.mark_unconfirmed(now.unix_ms);
            }
        }
        changed
    }
    pub(crate) fn invalidate(&mut self, now_ms: u64) {
        for TrackedResult { result, .. } in &mut self.entries {
            if result.status.is_pending() {
                result.mark_unconfirmed(now_ms);
            }
        }
    }
    /// The result `id` while OBS may still settle it; settled or evicted
    /// results never change again.
    fn pending_mut(&mut self, id: u64) -> Option<&mut OutputResult> {
        self.entries
            .iter_mut()
            .map(|tracked| &mut tracked.result)
            .find(|result| result.id == id)
            .filter(|result| result.status.is_pending())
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
mod tests;

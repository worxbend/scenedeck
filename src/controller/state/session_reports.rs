//! Report collection lives with application state, independent of open pages.

use super::AppState;
use crate::domain::{
    connection::status::ObsStatus,
    outputs::{output::OutputKind, output_result::OutputResult},
    reporting::{
        activity::{ActivityOrigin, ActivityRecord},
        session_report::{
            HealthAlertKind, HealthPhase, ReportEndReason, ReportEvent, ReportId, ReportIdNow,
            ReportOrigin, ReportSample, SessionReport,
        },
    },
    revision::Generation,
};
use crate::infra::clock::Now;
use crate::infra::perf::{self, Counter};
use std::{
    collections::{BTreeMap, VecDeque},
    time::Instant,
};

const MEMORY_LIMIT: usize = 8;
#[cfg(test)]
mod tests;
type HealthKey = (HealthAlertKind, Option<String>, Option<u64>);

/// Identifies only the observation interval stopped for a pending app exit.
#[derive(Debug, Clone)]
pub(crate) struct ReportExit {
    id: String,
    at: u64,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ReportsState {
    pub entries: VecDeque<SessionReport>,
    pub revision: Generation,
    activity_after: u64,
    output_baseline: u64,
    outputs: BTreeMap<u64, OutputResult>,
    scene: Option<(Option<String>, Option<String>)>,
    sample_at: Option<Instant>,
    health: BTreeMap<HealthKey, HealthPhase>,
    /// `(archive generation, session number, session epoch)` last copied in.
    bookmark_stamp: Option<(u64, u64, u64)>,
    generations: BTreeMap<u64, String>,
    next_run: Generation,
}

impl ReportsState {
    fn current(&mut self) -> Option<&mut SessionReport> {
        self.entries.back_mut().filter(|entry| entry.is_open())
    }

    pub fn bind_generation(&mut self, generation: u64) {
        let Some(id) = self
            .current()
            .and_then(|report| report.bind_generation().map(str::to_owned))
        else {
            return;
        };
        self.generations.insert(generation, id);
    }

    fn push(&mut self, timestamp: u64, event: ReportEvent) {
        if let Some(report) = self.current() {
            report.record(timestamp, event);
            self.revision.advance();
        }
    }
}

/// Why resetting the session to `status` ends its open report.
pub(super) fn end_reason(status: &ObsStatus) -> ReportEndReason {
    match status {
        ObsStatus::Disconnected => ReportEndReason::Disconnected,
        ObsStatus::Error(_) => ReportEndReason::ConnectionError,
        ObsStatus::Connecting | ObsStatus::Connected { .. } => ReportEndReason::Reconnected,
    }
}

impl AppState {
    pub(crate) fn prepare_report_exit(&mut self, now: Now) -> Option<ReportExit> {
        self.collect_report(now);
        let baseline = self.reports.output_baseline;
        let report = self.reports.current()?;
        // Uncertainty belongs to this report's observation boundary. Leave live
        // request state intact: a cancelled exit can still receive its real ack.
        for result in self
            .workspace
            .output_results
            .entries()
            .filter(|result| result.id > baseline && result.status.is_pending())
        {
            let mut result = result.clone();
            result.mark_unconfirmed(now.unix_ms);
            report.record(now.unix_ms, ReportEvent::Output(result));
        }
        report.finish(ReportEndReason::ExitRequested, now.unix_ms);
        let marker = ReportExit {
            id: report.id().to_owned(),
            at: now.unix_ms,
        };
        self.reports.revision.advance();
        self.stage_report_history();
        self.report_history.urgent = true;
        Some(marker)
    }

    pub(crate) fn resume_report_exit(&mut self, marker: &ReportExit, reason: &str, now: Now) {
        if !self.obs_status.is_connected() {
            return;
        }
        let Some(report) =
            self.reports.entries.back_mut().filter(|report| {
                report.id() == marker.id && report.ended_unix_ms() == Some(marker.at)
            })
        else {
            return;
        };
        if self
            .bookmarks
            .session_context()
            .is_none_or(|session| session.epoch() != report.started_unix_ms())
        {
            return;
        }
        report.reopen(
            now.unix_ms,
            ActivityRecord {
                timestamp_unix_ms: now.unix_ms,
                origin: ActivityOrigin::Connection,
                description: reason.into(),
            },
        );
        self.reports.revision.advance();
        self.collect_report(now);
        self.stage_report_history();
        self.report_history.urgent = true;
    }

    pub(super) fn begin_report(&mut self, now: Now) {
        let Some(session) = self.bookmarks.session_context() else {
            return;
        };
        let Some(connection_id) = self.connected_connection_id.clone() else {
            return;
        };
        let Some(endpoint) = self.scope.connected_endpoint().map(str::to_owned) else {
            return;
        };
        let connection_name = self
            .config
            .connection_profiles()
            .into_iter()
            .find(|profile| profile.id.as_str() == connection_id.as_str())
            .map(|profile| profile.name);
        self.reports.next_run.advance();
        let seq = self.reports.next_run.get();
        let id = ReportId::allocate(
            ReportIdNow {
                started_unix_ms: session.epoch(),
                session_id: session.persisted_number(),
                now_unix_ms: now.unix_ms,
            },
            std::process::id(),
            seq,
        )
        .disambiguate(|candidate| {
            self.report_history
                .archive
                .entries
                .iter()
                .any(|old| old.id() == candidate)
        });
        let report_id = id.as_str().to_owned();
        let report = SessionReport::begin(
            ReportOrigin {
                session_id: session.persisted_number(),
                started_unix_ms: session.epoch(),
                connection_id: connection_id.into(),
                endpoint,
                connection_name,
            },
            id,
        );
        if self.config.session_history.enabled {
            self.report_history.eligible.insert(report_id.clone());
            self.report_history.owned.insert(report_id);
        }
        let reports = &mut self.reports;
        while reports.entries.len() >= MEMORY_LIMIT {
            reports.entries.pop_front();
        }
        reports.entries.push_back(report);
        reports.activity_after = self.workspace.activity.received();
        reports.output_baseline = self
            .workspace
            .output_results
            .entries()
            .map(|entry| entry.id)
            .max()
            .unwrap_or(0);
        reports.outputs.clear();
        reports.scene = None;
        reports.bookmark_stamp = None;
        reports.sample_at = None;
        reports.health.clear();
        reports.revision.advance();
        reports.generations.retain(|_, id| {
            reports.entries.iter().any(|report| report.id() == id)
                || self
                    .report_history
                    .archive
                    .entries
                    .iter()
                    .any(|report| report.id() == id)
        });
    }

    pub(crate) fn finish_report(&mut self, reason: ReportEndReason, now: Now) {
        self.collect_report(now);
        if let Some(report) = self.reports.current() {
            report.finish(reason, now.unix_ms);
            self.reports.revision.advance();
            self.stage_report_history();
            self.report_history.urgent = true;
        }
    }

    pub(super) fn report_output_ack(&mut self, kind: OutputKind, now: Now) {
        self.collect_report(now);
        self.reports
            .push(now.unix_ms, ReportEvent::OutputAcknowledged { kind });
    }

    /// Terminal audit may arrive after reset or after a replacement connects.
    /// Its connection generation, never its endpoint text, identifies its report.
    pub(super) fn report_terminal_audit(&mut self, generation: u64) {
        let reports = &mut self.reports;
        let Some(id) = reports.generations.get(&generation).cloned() else {
            return;
        };
        let report = reports.entries.iter_mut().find(|report| report.id() == id);
        let report = if let Some(report) = report {
            report
        } else {
            let Some(report) = self
                .report_history
                .archive
                .entries
                .iter_mut()
                .find(|report| report.id() == id)
            else {
                return;
            };
            self.report_history.revision += 1;
            self.report_history.urgent = true;
            report
        };
        if let Some(record) = self.workspace.activity.entries.back() {
            report.record(
                record.timestamp_unix_ms,
                ReportEvent::Activity(record.clone()),
            );
            reports.revision.advance();
            reports.activity_after = self.workspace.activity.received();
        }
    }

    /// Call after each accepted event and on the app-owned health tick. Only new
    /// evidence is copied; a timer tick does not synthesize an OBS measurement.
    #[cfg_attr(feature = "perf-trace", tracing::instrument(level = "trace", skip_all))]
    pub(crate) fn collect_report(&mut self, now: Now) {
        let Now { instant, unix_ms } = now;
        perf::count(Counter::ReportCollection);
        let reports = &mut self.reports;
        if reports.current().is_none() {
            return;
        }
        reports
            .current()
            .unwrap()
            .observe_collection(self.scope.current_collection());
        let received = self.workspace.activity.received();
        if reports.activity_after != received {
            if let Some((first, _)) = self.workspace.activity.numbered().next() {
                let missed = first.saturating_sub(reports.activity_after.saturating_add(1));
                if missed > 0 {
                    reports.current().unwrap().add_activity_gap(missed);
                    reports.revision.advance();
                }
            }
            for (sequence, record) in self.workspace.activity.numbered() {
                if sequence > reports.activity_after {
                    reports.push(
                        record.timestamp_unix_ms,
                        ReportEvent::Activity(record.clone()),
                    );
                }
            }
            reports.activity_after = received;
        }
        for entry in self.workspace.output_results.entries() {
            if entry.id > reports.output_baseline && reports.outputs.get(&entry.id) != Some(entry) {
                reports.push(entry.updated_unix_ms, ReportEvent::Output(entry.clone()));
                reports.outputs.insert(entry.id, entry.clone());
            }
        }
        reports.outputs.retain(|id, _| {
            self.workspace
                .output_results
                .entries()
                .any(|entry| entry.id == *id)
        });

        let collection = self.scope.current_collection();
        let scene_name = self.scene_inventory.current_id.as_deref();
        if scene_view_differs(&reports.scene, collection, scene_name) {
            let scene = (collection.map(String::from), scene_name.map(String::from));
            reports.push(
                unix_ms,
                ReportEvent::Scene {
                    collection: scene.0.clone(),
                    scene: scene.1.clone(),
                },
            );
            reports.scene = Some(scene);
        }
        if let (Some(at), Some(stats)) = (self.obs_stats_observed_at, self.obs_stats) {
            if at <= instant && reports.sample_at.is_none_or(|previous| at > previous) {
                let timestamp = unix_ms.saturating_sub(
                    instant.duration_since(at).as_millis().min(u64::MAX as u128) as u64,
                );
                reports.current().unwrap().sample(ReportSample::new(
                    timestamp,
                    stats,
                    self.stream_bitrate_kbps,
                    self.stream_health,
                ));
                reports.sample_at = Some(at);
                reports.revision.advance();
            }
        }
        let mut alerts = BTreeMap::new();
        for alert in self.health.alerts(instant) {
            let input = alert.kind.input().map(|input| input.name.clone());
            alerts.insert(
                (alert.kind.into(), input, alert.event_id),
                alert.phase.into(),
            );
        }
        for (key @ (kind, input, _), phase) in &alerts {
            if reports.health.get(key) != Some(phase) {
                reports.push(
                    unix_ms,
                    ReportEvent::Health {
                        kind: *kind,
                        input: input.clone(),
                        phase: Some(*phase),
                    },
                );
            }
        }
        let cleared: Vec<_> = reports
            .health
            .keys()
            .filter(|key| !alerts.contains_key(*key))
            .cloned()
            .collect();
        for (kind, input, _) in cleared {
            reports.push(
                unix_ms,
                ReportEvent::Health {
                    kind,
                    input,
                    phase: None,
                },
            );
        }
        if reports.health != alerts {
            reports.health = alerts;
        }
        // A failed bookmark archive load may be retried during this connection.
        // Its session number can then become available without changing the clock.
        if let Some(session) = self.bookmarks.session_context() {
            let stamp = self.bookmarks.bookmark_sync_key(session);
            if reports.bookmark_stamp != Some(stamp) {
                let report = reports.current().unwrap();
                if session.epoch() == report.started_unix_ms() {
                    let changed = report.sync_bookmarks(stamp.1, self.bookmarks.ids_for(session));
                    reports.bookmark_stamp = Some(stamp);
                    if changed {
                        reports.revision.advance();
                    }
                }
            }
        }
    }
}

fn scene_view_differs(
    stored: &Option<(Option<String>, Option<String>)>,
    collection: Option<&str>,
    scene: Option<&str>,
) -> bool {
    stored
        .as_ref()
        .map(|(left, right)| (left.as_deref(), right.as_deref()))
        != Some((collection, scene))
}

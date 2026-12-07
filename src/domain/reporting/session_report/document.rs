//! The review snapshot and the redaction an export applies to it.

use super::super::bookmark::Bookmark;
use super::super::redaction::{Matching, Scrubber, REDACTED};
use super::{ReportEndReason, ReportEvent, SessionReport};
use crate::domain::connection::endpoint::ObsEndpoint;
use crate::domain::outputs::output_result::OutputResult;
use serde::{Deserialize, Serialize};

/// A review/export snapshot. Bookmarks use their latest saved/local names.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct ReportDocument {
    pub(crate) report: SessionReport,
    pub(crate) bookmarks: Vec<Bookmark>,
}

impl ReportDocument {
    /// Leave out the OBS endpoint and connection name, including endpoints,
    /// their bare hosts and the connection name where free text quotes them
    /// as whole tokens. The opaque connection ID stays for correlation.
    ///
    /// Run [`Self::redact_host_paths`] first when both apply: a path that
    /// quotes the host or connection name no longer matches once those are
    /// scrubbed, and the rest of the path would leak.
    pub(crate) fn redact_endpoint(&mut self) {
        let mut identifiers = Vec::new();
        identifiers.push(std::mem::take(&mut self.report.endpoint));
        for result in self.output_results_mut() {
            identifiers.push(std::mem::take(&mut result.scope.endpoint));
        }
        for note in &mut self.bookmarks {
            identifiers.push(std::mem::take(&mut note.endpoint));
        }
        let connection_name = self.report.connection_name.take();
        let had_connection_name = connection_name.is_some();
        let hosts: Vec<String> = identifiers
            .iter()
            .filter_map(|endpoint| quoted_host(endpoint))
            .collect();
        identifiers.extend(hosts);
        identifiers.extend(connection_name);
        self.scrub_free_text(&Scrubber::new(identifiers, Matching::WholeToken));
        self.report.endpoint = REDACTED.into();
        if had_connection_name {
            self.report.connection_name = Some(REDACTED.into());
        }
        for result in self.output_results_mut() {
            result.scope.endpoint = REDACTED.into();
        }
        for note in &mut self.bookmarks {
            note.endpoint = REDACTED.into();
        }
    }

    /// Leave out every OBS host path, including paths quoted in free text.
    pub(crate) fn redact_host_paths(&mut self) {
        let mut paths = Vec::new();
        let mut had_path = Vec::new();
        for result in self.output_results_mut() {
            had_path.push(result.path.is_some());
            if let Some(path) = result.path.take() {
                paths.push(path);
            }
        }
        self.scrub_free_text(&Scrubber::new(paths, Matching::Anywhere));
        for (result, had_path) in self.output_results_mut().zip(had_path) {
            if had_path {
                result.path = Some(REDACTED.into());
            }
        }
    }

    fn output_results_mut(&mut self) -> impl Iterator<Item = &mut OutputResult> {
        self.report
            .events
            .iter_mut()
            .filter_map(|record| match &mut record.event {
                ReportEvent::Output(result) => Some(result),
                _ => None,
            })
    }

    /// Scrub every free-text field a report or its bookmarks can carry.
    fn scrub_free_text(&mut self, scrubber: &Scrubber) {
        let scrub = |text: &mut String| scrubber.scrub(text);
        for record in &mut self.report.events {
            match &mut record.event {
                ReportEvent::Activity(activity) => scrub(&mut activity.description),
                ReportEvent::Output(result) => result.detail.iter_mut().for_each(scrub),
                ReportEvent::Ended {
                    reason: ReportEndReason::Other(text),
                } => scrub(text),
                ReportEvent::OutputAcknowledged { .. }
                | ReportEvent::Scene { .. }
                | ReportEvent::Health { .. }
                | ReportEvent::Ended { .. } => {}
            }
        }
        for note in &mut self.bookmarks {
            scrub(&mut note.name);
        }
    }
}

/// The host of a stored `host:port` endpoint key, without the brackets an
/// IPv6 host carries there, because OBS errors quote it either way.
fn quoted_host(endpoint: &str) -> Option<String> {
    ObsEndpoint::stored_host(endpoint).map(str::to_owned)
}

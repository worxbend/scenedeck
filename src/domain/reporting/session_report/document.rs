//! The review snapshot and the redaction an export applies to it.

use super::super::bookmark::Bookmark;
use super::super::redaction::{Matching, Scrubber, REDACTED};
use super::{ReportEndReason, ReportEvent, SessionReport};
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
        let scrubber = Scrubber::new(self.connection_identifiers(), Matching::WholeToken);
        self.scrub_free_text(&scrubber);
        self.report.endpoint = REDACTED.into();
        if self.report.connection_name.is_some() {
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
        let paths: Vec<String> = self
            .output_results()
            .filter_map(|result| result.path.clone())
            .collect();
        self.scrub_free_text(&Scrubber::new(paths, Matching::Anywhere));
        for path in self
            .output_results_mut()
            .filter_map(|result| result.path.as_mut())
        {
            *path = REDACTED.into();
        }
    }

    /// Every endpoint the report recorded, the bare host of each, and the
    /// connection name: the values that identify where OBS runs.
    fn connection_identifiers(&self) -> Vec<String> {
        let endpoints: Vec<String> = std::iter::once(&self.report.endpoint)
            .chain(self.output_results().map(|result| &result.scope.endpoint))
            .chain(self.bookmarks.iter().map(|note| &note.endpoint))
            .cloned()
            .collect();
        let hosts: Vec<String> = endpoints
            .iter()
            .filter_map(|key| quoted_host(key))
            .collect();
        endpoints
            .into_iter()
            .chain(hosts)
            .chain(self.report.connection_name.clone())
            .collect()
    }

    fn output_results(&self) -> impl Iterator<Item = &OutputResult> {
        self.report
            .events
            .iter()
            .filter_map(|record| match &record.event {
                ReportEvent::Output(result) => Some(result),
                _ => None,
            })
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
    let (host, _port) = endpoint.rsplit_once(':')?;
    let unbracketed = host
        .strip_prefix('[')
        .and_then(|inner| inner.strip_suffix(']'))
        .unwrap_or(host);
    Some(unbracketed.to_owned())
}

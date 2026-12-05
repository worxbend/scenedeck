//! Bounded factual session reports. Acknowledgements never supply file evidence.

use super::{
    activity::ActivityRecord,
    bookmark::Bookmark,
    redaction::{Matching, Scrubber, REDACTED},
};
use crate::domain::diagnostics::{
    health::{AlertKind, AlertPhase, AudioAlert, OutputAlert, StatsAlert},
    observation::{ObsStats, StreamHealth},
};
use crate::domain::kernel::string_enum::string_enum;
use crate::domain::outputs::{output::OutputKind, output_result::OutputResult};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

pub(crate) const EVENT_LIMIT: usize = 4_096;
pub(crate) const SAMPLE_LIMIT: usize = 2_048;
pub(crate) const HISTORY_LIMIT: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct HistoryPolicy {
    pub(crate) enabled: bool,
    pub(crate) retain_sessions: usize,
}

impl Default for HistoryPolicy {
    fn default() -> Self {
        Self {
            enabled: false,
            retain_sessions: 8,
        }
    }
}

impl HistoryPolicy {
    pub(crate) fn limit(&self) -> usize {
        self.retain_sessions.clamp(1, HISTORY_LIMIT)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub(crate) enum ReportEvent {
    Activity(ActivityRecord),
    Output(OutputResult),
    OutputAcknowledged {
        kind: OutputKind,
    },
    Scene {
        collection: Option<String>,
        scene: Option<String>,
    },
    Health {
        kind: HealthAlertKind,
        input: Option<String>,
        /// `None` records that the alert disappeared, which does not imply recovery.
        phase: Option<HealthPhase>,
    },
    Ended {
        reason: ReportEndReason,
    },
}

string_enum! {
    /// The kind of health alert a report recorded. The audio input an alert
    /// names is stored beside it as text, so the kind keeps no input index.
    ///
    /// Declared in wire-name order, so health records written in one pass keep
    /// the alphabetical order they had while the kind was stored as text.
    #[derive(PartialOrd, Ord)]
    pub(crate) enum HealthAlertKind {
        AudioClipping => "audio_clipping",
        AudioSilence => "audio_silence",
        ConnectionLost => "connection_lost",
        EncoderOverload => "encoder_overload",
        LowDisk => "low_disk",
        NetworkDrops => "network_drops",
        RecordStopped => "record_stopped",
        RenderOverload => "render_overload",
        StreamStopped => "stream_stopped",
    }
}

impl From<AlertKind> for HealthAlertKind {
    fn from(kind: AlertKind) -> Self {
        match kind {
            AlertKind::Output(OutputAlert::ConnectionLost) => Self::ConnectionLost,
            AlertKind::Output(OutputAlert::StreamStopped) => Self::StreamStopped,
            AlertKind::Output(OutputAlert::RecordStopped) => Self::RecordStopped,
            AlertKind::Stats(StatsAlert::NetworkDrops) => Self::NetworkDrops,
            AlertKind::Stats(StatsAlert::RenderOverload) => Self::RenderOverload,
            AlertKind::Stats(StatsAlert::EncoderOverload) => Self::EncoderOverload,
            AlertKind::Stats(StatsAlert::LowDisk) => Self::LowDisk,
            AlertKind::Audio(AudioAlert::Silence(_)) => Self::AudioSilence,
            AlertKind::Audio(AudioAlert::Clipping(_)) => Self::AudioClipping,
        }
    }
}

string_enum! {
    /// The phase a recorded health alert was observed in.
    pub(crate) enum HealthPhase {
        Active => "active",
        Recovering => "recovering",
        Unobserved => "unobserved",
    }
}

impl From<AlertPhase> for HealthPhase {
    fn from(phase: AlertPhase) -> Self {
        match phase {
            AlertPhase::Active => Self::Active,
            AlertPhase::Recovering => Self::Recovering,
            AlertPhase::Unobserved => Self::Unobserved,
        }
    }
}

/// Why a report's observation session ended. Stored as a stable code and
/// localized only when shown. Reports written before the codes existed hold
/// a translated label instead; it loads as `Other` and is written back verbatim.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(from = "String")]
pub(crate) enum ReportEndReason {
    /// A new connection replaced the one the session observed.
    Reconnected,
    AppClosed,
    ExitRequested,
    Disconnected,
    ConnectionError,
    /// Free text from a report written before the codes existed.
    Other(String),
}

impl ReportEndReason {
    /// Every coded reason; legacy free text is the only other value.
    pub(crate) const CODED: [Self; 5] = [
        Self::Reconnected,
        Self::AppClosed,
        Self::ExitRequested,
        Self::Disconnected,
        Self::ConnectionError,
    ];

    /// The stored text: a stable code, or legacy free text kept verbatim.
    pub(crate) fn as_str(&self) -> &str {
        match self {
            Self::Reconnected => "reconnected",
            Self::AppClosed => "app_closed",
            Self::ExitRequested => "exit_requested",
            Self::Disconnected => "disconnected",
            Self::ConnectionError => "connection_error",
            Self::Other(text) => text,
        }
    }
}

impl From<String> for ReportEndReason {
    fn from(text: String) -> Self {
        Self::CODED
            .into_iter()
            .find(|reason| reason.as_str() == text)
            .unwrap_or(Self::Other(text))
    }
}

impl Serialize for ReportEndReason {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct ReportRecord {
    pub(crate) timestamp_unix_ms: u64,
    pub(crate) collection: Option<String>,
    pub(crate) event: ReportEvent,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct ReportSample {
    pub(crate) timestamp_unix_ms: u64,
    pub(crate) cpu_percent: Option<f64>,
    pub(crate) fps: Option<f64>,
    pub(crate) render_ms: Option<f64>,
    pub(crate) free_disk_mib: Option<f64>,
    pub(crate) bitrate_kbps: Option<f64>,
    pub(crate) render_skipped_frames: u32,
    pub(crate) output_skipped_frames: u32,
    pub(crate) stream_skipped_frames: Option<u32>,
}

fn measured(value: f64) -> Option<f64> {
    (value.is_finite() && value >= 0.0).then_some(value)
}

impl ReportSample {
    pub(crate) fn new(
        timestamp_unix_ms: u64,
        stats: ObsStats,
        bitrate: Option<f64>,
        stream: Option<StreamHealth>,
    ) -> Self {
        Self {
            timestamp_unix_ms,
            cpu_percent: measured(stats.cpu_usage_percent),
            fps: measured(stats.active_fps),
            render_ms: measured(stats.average_frame_render_time_ms),
            free_disk_mib: stats.free_disk_mib.and_then(measured),
            bitrate_kbps: bitrate.and_then(measured),
            render_skipped_frames: stats.render_skipped_frames,
            output_skipped_frames: stats.output_skipped_frames,
            stream_skipped_frames: stream
                .filter(|stream| stream.active)
                .map(|stream| stream.skipped_frames),
        }
    }
}

/// The clocks and session number baked into a live report id.
#[derive(Clone, Copy)]
pub(crate) struct ReportIdNow {
    pub(crate) started_unix_ms: u64,
    pub(crate) session_id: u64,
    pub(crate) now_unix_ms: u64,
}

/// The text that identifies one report on disk and in memory.
///
/// Live ids come only from [`ReportId::allocate`]. The stored field stays a
/// string, so a report written before this type existed still loads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReportId(String);

impl ReportId {
    /// `{started}-{session}-{seq}-{pid}-{now}`, the text a live report has always used.
    pub(crate) fn allocate(now: ReportIdNow, pid: u32, seq: u64) -> Self {
        Self(format!(
            "{}-{}-{}-{}-{}",
            now.started_unix_ms, now.session_id, seq, pid, now.now_unix_ms
        ))
    }

    /// Grows a trailing `x` while `taken` says this text is already in history.
    pub(crate) fn disambiguate(mut self, taken: impl Fn(&str) -> bool) -> Self {
        while taken(self.as_str()) {
            self.0.push('x');
        }
        self
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<ReportId> for String {
    fn from(id: ReportId) -> Self {
        id.0
    }
}

/// Where a live report starts, apart from the id history may already hold.
pub(crate) struct ReportOrigin {
    pub(crate) session_id: u64,
    pub(crate) started_unix_ms: u64,
    pub(crate) connection_id: String,
    pub(crate) endpoint: String,
    pub(crate) connection_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SessionReport {
    version: u32,
    id: String,
    session_id: u64,
    connection_id: String,
    #[serde(default)]
    connection_name: Option<String>,
    endpoint: String,
    started_unix_ms: u64,
    ended_unix_ms: Option<u64>,
    /// Loaded from a previous app run without a recorded session end.
    #[serde(default)]
    interrupted: bool,
    collection: Option<String>,
    events: VecDeque<ReportRecord>,
    omitted_events: u64,
    activity_gaps: u64,
    samples: VecDeque<ReportSample>,
    samples_seen: u64,
    omitted_samples: u64,
    peak_cpu_percent: Option<f64>,
    minimum_fps: Option<f64>,
    /// Resolve against the separately saved bookmark archive; deletion stays deletion.
    bookmark_ids: Vec<u64>,
}

impl SessionReport {
    #[cfg(test)]
    pub(crate) fn new(
        session_id: u64,
        started_unix_ms: u64,
        connection_id: String,
        endpoint: String,
    ) -> Self {
        Self::open(
            ReportOrigin {
                session_id,
                started_unix_ms,
                connection_id,
                endpoint,
                connection_name: None,
            },
            format!("{started_unix_ms}-{session_id}"),
        )
    }

    /// Opens a live report under an id [`ReportId::allocate`] already made unique.
    pub(crate) fn begin(origin: ReportOrigin, id: ReportId) -> Self {
        Self::open(origin, id.into())
    }

    fn open(origin: ReportOrigin, id: String) -> Self {
        Self {
            version: 1,
            id,
            session_id: origin.session_id,
            connection_id: origin.connection_id,
            connection_name: origin.connection_name,
            endpoint: origin.endpoint,
            started_unix_ms: origin.started_unix_ms,
            ended_unix_ms: None,
            interrupted: false,
            collection: None,
            events: VecDeque::new(),
            omitted_events: 0,
            activity_gaps: 0,
            samples: VecDeque::new(),
            samples_seen: 0,
            omitted_samples: 0,
            peak_cpu_percent: None,
            minimum_fps: None,
            bookmark_ids: Vec::new(),
        }
    }

    pub(crate) fn version(&self) -> u32 {
        self.version
    }

    pub(crate) fn id(&self) -> &str {
        &self.id
    }

    pub(crate) fn session_id(&self) -> u64 {
        self.session_id
    }

    pub(crate) fn connection_id(&self) -> &str {
        &self.connection_id
    }

    pub(crate) fn connection_name(&self) -> Option<&str> {
        self.connection_name.as_deref()
    }

    pub(crate) fn endpoint(&self) -> &str {
        &self.endpoint
    }

    pub(crate) fn started_unix_ms(&self) -> u64 {
        self.started_unix_ms
    }

    pub(crate) fn ended_unix_ms(&self) -> Option<u64> {
        self.ended_unix_ms
    }

    pub(crate) fn is_open(&self) -> bool {
        self.ended_unix_ms.is_none()
    }

    pub(crate) fn interrupted(&self) -> bool {
        self.interrupted
    }

    pub(crate) fn events(&self) -> &VecDeque<ReportRecord> {
        &self.events
    }

    pub(crate) fn omitted_events(&self) -> u64 {
        self.omitted_events
    }

    pub(crate) fn activity_gaps(&self) -> u64 {
        self.activity_gaps
    }

    pub(crate) fn samples(&self) -> &VecDeque<ReportSample> {
        &self.samples
    }

    pub(crate) fn samples_seen(&self) -> u64 {
        self.samples_seen
    }

    pub(crate) fn omitted_samples(&self) -> u64 {
        self.omitted_samples
    }

    pub(crate) fn peak_cpu_percent(&self) -> Option<f64> {
        self.peak_cpu_percent
    }

    pub(crate) fn minimum_fps(&self) -> Option<f64> {
        self.minimum_fps
    }

    pub(crate) fn bookmark_ids(&self) -> &[u64] {
        &self.bookmark_ids
    }

    #[cfg(test)]
    pub(crate) fn name_connection(&mut self, name: impl Into<String>) {
        self.connection_name = Some(name.into());
    }

    /// The id an open report lends to the connection generation that started it.
    ///
    /// A finished report is not rebound. Terminal audit keeps the generation
    /// captured when the session connected.
    pub(crate) fn bind_generation(&self) -> Option<&str> {
        self.is_open().then_some(self.id.as_str())
    }

    /// The collection later evidence is stamped with, before the scene event lands.
    pub(crate) fn observe_collection(&mut self, collection: Option<String>) {
        self.collection = collection;
    }

    pub(crate) fn add_activity_gap(&mut self, missed: u64) {
        self.activity_gaps += missed;
    }

    /// Points the report at the bookmarks of this observation.
    ///
    /// Returns whether the stored session number or the id list changed.
    pub(crate) fn sync_bookmarks(&mut self, session_id: u64, bookmark_ids: Vec<u64>) -> bool {
        if self.session_id == session_id && self.bookmark_ids == bookmark_ids {
            return false;
        }
        self.session_id = session_id;
        self.bookmark_ids = bookmark_ids;
        true
    }

    /// A previous run loaded this report without an end. The end time stays unknown.
    pub(crate) fn mark_interrupted(&mut self) {
        self.interrupted = true;
    }

    pub(crate) fn record(&mut self, timestamp_unix_ms: u64, event: ReportEvent) {
        if let ReportEvent::Scene { collection, .. } = &event {
            self.collection = collection.clone();
        }
        while self.events.len() >= EVENT_LIMIT {
            self.events.pop_front();
            self.omitted_events += 1;
        }
        self.events.push_back(ReportRecord {
            timestamp_unix_ms,
            collection: self.collection.clone(),
            event,
        });
    }

    /// Records why the observation ended, once. A second call leaves the report alone.
    pub(crate) fn finish(&mut self, reason: ReportEndReason, at_unix_ms: u64) {
        if self.ended_unix_ms.is_some() {
            return;
        }
        self.record(at_unix_ms, ReportEvent::Ended { reason });
        self.ended_unix_ms = Some(at_unix_ms);
    }

    /// Drops the end so the same report can take evidence again, and notes why.
    pub(crate) fn reopen(&mut self, at_unix_ms: u64, note: ActivityRecord) {
        self.ended_unix_ms = None;
        self.record(at_unix_ms, ReportEvent::Activity(note));
    }

    /// States an end time the fixture's own `Ended` event already explains.
    #[cfg(test)]
    pub(crate) fn close_at(&mut self, at_unix_ms: u64) {
        self.ended_unix_ms = Some(at_unix_ms);
    }

    /// States how many events the ring had already dropped, without replaying them.
    #[cfg(test)]
    pub(crate) fn disclose_omitted_events(&mut self, count: u64) {
        self.omitted_events = count;
    }

    pub(crate) fn sample(&mut self, sample: ReportSample) {
        self.samples_seen += 1;
        if let Some(cpu) = sample.cpu_percent {
            self.peak_cpu_percent = Some(
                self.peak_cpu_percent
                    .map_or(cpu, |previous| previous.max(cpu)),
            );
        }
        if let Some(fps) = sample.fps {
            self.minimum_fps = Some(self.minimum_fps.map_or(fps, |previous| previous.min(fps)));
        }
        while self.samples.len() >= SAMPLE_LIMIT {
            self.samples.pop_front();
            self.omitted_samples += 1;
        }
        self.samples.push_back(sample);
    }

    pub(crate) fn bookmarks(&self, archive: &[Bookmark]) -> Vec<Bookmark> {
        archive
            .iter()
            .filter(|note| {
                note.session_id == self.session_id
                    && note.session_started_unix_ms == self.started_unix_ms
                    && self.bookmark_ids.contains(&note.id)
            })
            .cloned()
            .collect()
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::reporting::activity::ActivityOrigin;
    use crate::domain::test_support::health;
    use crate::domain::test_support::session_report::{
        identifying_document, CONNECTION_NAME, ENDPOINT, HOST, HOST_PATH,
    };

    fn exported(document: &ReportDocument) -> String {
        serde_json::to_string(document).unwrap()
    }

    #[test]
    fn redacting_the_endpoint_removes_host_and_connection_name_everywhere() {
        let mut document = identifying_document();
        document.redact_endpoint();
        let text = exported(&document);
        assert!(!text.contains(HOST), "{text}");
        assert!(!text.contains(CONNECTION_NAME), "{text}");
        assert!(text.contains(HOST_PATH), "paths are a separate choice");
        assert_eq!(document.report.connection_id, "profile-id");
        assert_eq!(document.report.endpoint, REDACTED);
    }

    /// A redacted copy of a report on `endpoint`, named `name`, whose one
    /// activity reads `description`; returns that activity's text.
    fn description_after_redacting(endpoint: &str, name: &str, description: &str) -> String {
        let mut report = SessionReport::new(1, 10, "profile-id".into(), endpoint.into());
        report.connection_name = Some(name.into());
        report.record(
            20,
            ReportEvent::Activity(ActivityRecord {
                timestamp_unix_ms: 20,
                origin: ActivityOrigin::Connection,
                description: description.into(),
            }),
        );
        let mut document = ReportDocument {
            report,
            bookmarks: Vec::new(),
        };
        document.redact_endpoint();
        let ReportEvent::Activity(activity) = &document.report.events[0].event else {
            panic!("the report holds one activity");
        };
        activity.description.clone()
    }

    #[test]
    fn redacting_the_endpoint_scrubs_the_bare_host_and_connection_name_in_free_text() {
        let scrubbed = description_after_redacting(
            "host:4455",
            "Main",
            "host:4455 lost; host restarted (host), Main is back. host:44550 is not",
        );
        assert_eq!(
            scrubbed,
            "[redacted] lost; [redacted] restarted ([redacted]), [redacted] is back. \
             [redacted]:44550 is not"
        );
    }

    #[test]
    fn redacting_the_endpoint_keeps_words_that_only_contain_the_host_or_connection_name() {
        let text = "ghost hosting host_a obs-host MainStage Mains";
        assert_eq!(description_after_redacting("host:4455", "Main", text), text);
    }

    #[test]
    fn redacting_the_endpoint_scrubs_an_ipv6_host_with_or_without_brackets() {
        let scrubbed = description_after_redacting("[::1]:4455", "Main", "[::1] then ::1 refused");
        assert!(!scrubbed.contains("::1"), "{scrubbed}");
    }

    #[test]
    fn redacting_host_paths_removes_every_observed_path() {
        let mut document = identifying_document();
        document.redact_host_paths();
        let text = exported(&document);
        assert!(!text.contains("/home/alice"), "{text}");
        assert!(text.contains(ENDPOINT), "the endpoint is a separate choice");
        let ReportEvent::Output(result) = &document.report.events[0].event else {
            panic!("the fixture starts with an output result");
        };
        assert_eq!(result.path.as_deref(), Some(REDACTED));
    }

    #[test]
    fn redacting_paths_then_the_endpoint_removes_a_path_that_quotes_the_host() {
        let path = format!("/home/alice/{HOST}/replay.mkv");
        let mut document = identifying_document();
        if let ReportEvent::Output(result) = &mut document.report.events[0].event {
            result.path = Some(path.clone());
            result.detail = Some(format!("moving {path} failed"));
        }
        document.redact_host_paths();
        document.redact_endpoint();
        let ReportEvent::Output(result) = &document.report.events[0].event else {
            panic!("the fixture starts with an output result");
        };
        assert_eq!(result.detail.as_deref(), Some("moving [redacted] failed"));
    }

    #[test]
    fn redaction_never_rewrites_text_around_an_empty_identifier() {
        let mut document = identifying_document();
        document.report.endpoint.clear();
        document.bookmarks[0].endpoint.clear();
        if let ReportEvent::Output(result) = &mut document.report.events[0].event {
            result.scope.endpoint.clear();
            result.path = Some(String::new());
        }
        let before = document.report.events[1].clone();
        document.redact_endpoint();
        document.redact_host_paths();
        assert_eq!(document.report.events[1], before);
    }

    #[test]
    fn end_reason_text_without_a_code_loads_as_legacy_text_and_writes_back_verbatim() {
        for legacy in ["Getrennt", "SceneDeck closed", "Connecting…", ""] {
            let json = serde_json::to_string(legacy).unwrap();
            let reason: ReportEndReason = serde_json::from_str(&json).unwrap();
            assert_eq!(reason, ReportEndReason::Other(legacy.into()));
            assert_eq!(serde_json::to_string(&reason).unwrap(), json);
        }
    }

    #[test]
    fn bounds_disclose_omissions_and_keep_aggregates_from_evicted_samples() {
        let mut report = SessionReport::new(1, 10, "show".into(), "obs:4455".into());
        for index in 0..EVENT_LIMIT + 3 {
            report.record(
                index as u64,
                ReportEvent::Scene {
                    collection: Some("Interview".into()),
                    scene: Some(index.to_string()),
                },
            );
        }
        assert_eq!(report.events.len(), EVENT_LIMIT);
        assert_eq!(report.omitted_events, 3);
        assert_eq!(report.events.front().unwrap().timestamp_unix_ms, 3);
        assert!(report
            .events
            .iter()
            .all(|event| event.collection.as_deref() == Some("Interview")));
        let mut stats = health::stats();
        for index in 0..SAMPLE_LIMIT + 2 {
            stats.cpu_usage_percent = if index == 0 { 90.0 } else { 10.0 };
            stats.active_fps = if index == 0 { 12.0 } else { 60.0 };
            report.sample(ReportSample::new(index as u64, stats, None, None));
        }
        assert_eq!(report.samples.len(), SAMPLE_LIMIT);
        assert_eq!(report.samples_seen, SAMPLE_LIMIT as u64 + 2);
        assert_eq!(report.omitted_samples, 2);
        assert_eq!(report.peak_cpu_percent, Some(90.0));
        assert_eq!(report.minimum_fps, Some(12.0));
        assert_eq!(report.samples.front().unwrap().cpu_percent, Some(10.0));
    }

    #[test]
    fn invalid_measurements_remain_unavailable_after_json_roundtrip() {
        let mut stats = health::stats();
        stats.cpu_usage_percent = f64::NAN;
        stats.active_fps = f64::INFINITY;
        stats.free_disk_mib = Some(-1.0);
        let sample = ReportSample::new(10, stats, Some(f64::NEG_INFINITY), None);
        let decoded: ReportSample =
            serde_json::from_str(&serde_json::to_string(&sample).unwrap()).unwrap();
        assert_eq!(decoded, sample);
        assert_eq!(sample.cpu_percent, None);
        assert_eq!(sample.fps, None);
        assert_eq!(sample.free_disk_mib, None);
        assert_eq!(sample.bitrate_kbps, None);
        assert_eq!(sample.stream_skipped_frames, None);
    }

    #[test]
    fn report_id_text_is_started_session_sequence_pid_and_now() {
        let now = ReportIdNow {
            started_unix_ms: 1_000,
            session_id: 3,
            now_unix_ms: 1_500,
        };
        let render = |taken: fn(&str) -> bool| {
            ReportId::allocate(now, 42, 7)
                .disambiguate(taken)
                .as_str()
                .to_owned()
        };
        assert_eq!(render(|_| false), "1000-3-7-42-1500");
        assert_eq!(
            render(|text| text == "1000-3-7-42-1500"),
            "1000-3-7-42-1500x"
        );
        assert_eq!(render(|text| !text.ends_with("xx")), "1000-3-7-42-1500xx");
    }
}

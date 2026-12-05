//! The CSV export is a user-visible file format: spreadsheets and scripts
//! read its columns by position. One report fills every column and writes
//! every enum spelling the export puts in a cell, and the bytes must match
//! the checked-in `report-export.csv`.
//!
//! The fixture is stored with LF line ends and compared row by row, so a
//! checkout that rewrites line endings still passes, while the export itself
//! must end every row with CRLF. No cell in the fixture holds a line break
//! for the same reason; `csv_quotes_multiline_cells_and_neutralizes_formula_prefixes`
//! covers those.

use super::csv;
use crate::domain::{
    kernel::scope::ProductionScope,
    outputs::{
        output::OutputKind,
        output_result::{OutputResult, OutputResultKind, OutputResultStatus},
    },
    reporting::{
        activity::{ActivityOrigin, ActivityRecord},
        bookmark::{Bookmark, RecordingTime},
        session_report::{
            HealthAlertKind, HealthPhase, ReportDocument, ReportEndReason, ReportEvent,
            ReportSample, SessionReport,
        },
    },
};

const STARTED_UNIX_MS: u64 = 1_700_000_000_000;
const ENDPOINT: &str = "obs.example:4456";

fn activity_events() -> Vec<ReportEvent> {
    [
        (ActivityOrigin::Requested, "switch to \"Intro\", then wait"),
        (ActivityOrigin::Observed, "scene changed"),
        (ActivityOrigin::Failed, "=SUM(1,2)"),
        (ActivityOrigin::Connection, "connected"),
    ]
    .into_iter()
    .map(|(origin, description)| {
        ReportEvent::Activity(ActivityRecord {
            timestamp_unix_ms: STARTED_UNIX_MS,
            origin,
            description: description.into(),
        })
    })
    .collect()
}

fn scene_events() -> Vec<ReportEvent> {
    [Some("Intro"), None]
        .into_iter()
        .map(|scene| ReportEvent::Scene {
            collection: Some("Show".into()),
            scene: scene.map(Into::into),
        })
        .collect()
}

/// Every result carries a path, so the fixture shows that only an
/// observed result fills `obs_host_path`.
fn output_events() -> Vec<ReportEvent> {
    let kinds = [
        OutputResultKind::ReplaySave,
        OutputResultKind::RecordingStop,
        OutputResultKind::RecordingSplit,
        OutputResultKind::RecordingChapter,
        OutputResultKind::ReplaySave,
    ];
    let statuses = [
        OutputResultStatus::Requested,
        OutputResultStatus::Acknowledged,
        OutputResultStatus::Observed,
        OutputResultStatus::Failed,
        OutputResultStatus::Unconfirmed,
    ];
    let results = (1..).zip(kinds.into_iter().zip(statuses));
    let mut events: Vec<_> = results
        .map(|(id, (kind, status))| {
            ReportEvent::Output(OutputResult {
                id,
                kind,
                scope: ProductionScope {
                    endpoint: ENDPOINT.into(),
                    collection: "Show".into(),
                },
                status,
                requested_unix_ms: STARTED_UNIX_MS,
                updated_unix_ms: STARTED_UNIX_MS + 50,
                path: Some(format!("/obs/clip-{id}.mkv")),
                detail: None,
            })
        })
        .collect();
    events.extend(
        [OutputKind::Stream, OutputKind::Record]
            .map(|kind| ReportEvent::OutputAcknowledged { kind }),
    );
    events
}

/// Phases cycle through every spelling, and `None` writes `cleared`.
fn health_events() -> Vec<ReportEvent> {
    let kinds = [
        HealthAlertKind::AudioClipping,
        HealthAlertKind::AudioSilence,
        HealthAlertKind::ConnectionLost,
        HealthAlertKind::EncoderOverload,
        HealthAlertKind::LowDisk,
        HealthAlertKind::NetworkDrops,
        HealthAlertKind::RecordStopped,
        HealthAlertKind::RenderOverload,
        HealthAlertKind::StreamStopped,
    ];
    let phases = [
        Some(HealthPhase::Active),
        Some(HealthPhase::Recovering),
        Some(HealthPhase::Unobserved),
        None,
    ];
    kinds
        .into_iter()
        .zip(phases.into_iter().cycle())
        .map(|(kind, phase)| ReportEvent::Health {
            kind,
            input: matches!(
                kind,
                HealthAlertKind::AudioClipping | HealthAlertKind::AudioSilence
            )
            .then(|| "Mic".into()),
            phase,
        })
        .collect()
}

fn end_events() -> Vec<ReportEvent> {
    [
        ReportEndReason::Reconnected,
        ReportEndReason::AppClosed,
        ReportEndReason::ExitRequested,
        ReportEndReason::Disconnected,
        ReportEndReason::ConnectionError,
        ReportEndReason::Other("Verbindung getrennt".into()),
    ]
    .map(|reason| ReportEvent::Ended { reason })
    .into()
}

/// A full sample, then one with every optional measurement missing.
fn samples() -> [ReportSample; 2] {
    let measured = ReportSample {
        timestamp_unix_ms: STARTED_UNIX_MS + 5_000,
        cpu_percent: Some(12.5),
        fps: Some(60.0),
        render_ms: Some(4.25),
        free_disk_mib: Some(2048.0),
        bitrate_kbps: Some(6000.5),
        render_skipped_frames: 1,
        output_skipped_frames: 2,
        stream_skipped_frames: Some(3),
    };
    let unmeasured = ReportSample {
        timestamp_unix_ms: STARTED_UNIX_MS + 6_000,
        cpu_percent: None,
        fps: None,
        render_ms: None,
        free_disk_mib: None,
        bitrate_kbps: None,
        render_skipped_frames: 0,
        output_skipped_frames: 0,
        stream_skipped_frames: None,
    };
    [measured, unmeasured]
}

fn bookmark() -> Bookmark {
    Bookmark {
        id: 1,
        name: "+1 take, \"best\"".into(),
        created_unix_ms: STARTED_UNIX_MS + 7_000,
        session_id: 7,
        session_started_unix_ms: STARTED_UNIX_MS,
        session_elapsed_ms: 7_000,
        connection_id: "show".into(),
        endpoint: ENDPOINT.into(),
        collection: Some("Show".into()),
        scene: Some("Intro".into()),
        recording: RecordingTime::Observed {
            duration_ms: 1_500,
            paused: false,
            age_ms: 40,
        },
    }
}

fn every_column_document() -> ReportDocument {
    let mut report = SessionReport::new(7, STARTED_UNIX_MS, "show".into(), ENDPOINT.into());
    report.connection_name = Some("Show PC".into());
    report.ended_unix_ms = Some(STARTED_UNIX_MS + 9_000);
    report.interrupted = true;
    report.omitted_events = 2;
    report.activity_gaps = 1;
    let events = [
        scene_events(),
        activity_events(),
        output_events(),
        health_events(),
        end_events(),
    ];
    for (step, event) in (1..).zip(events.into_iter().flatten()) {
        report.push(STARTED_UNIX_MS + 100 * step, event);
    }
    for sample in samples() {
        report.sample(sample);
    }
    let bookmark = bookmark();
    report.bookmark_ids.push(bookmark.id);
    ReportDocument {
        report,
        bookmarks: vec![bookmark],
    }
}

#[test]
fn csv_export_matches_the_golden_fixture() {
    let written = csv(&every_column_document()).expect("report serializes");
    let golden = include_str!("../fixtures/report-export.csv");

    assert!(written.ends_with("\r\n"), "rows end with CRLF");
    let written_rows: Vec<_> = written.split_terminator("\r\n").collect();
    let golden_rows: Vec<_> = golden.lines().collect();
    for (number, (row, expected)) in (1..).zip(written_rows.iter().zip(&golden_rows)) {
        assert_eq!(row, expected, "report-export.csv line {number}");
    }
    assert_eq!(written_rows.len(), golden_rows.len(), "row count");
}

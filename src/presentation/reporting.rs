//! Labels for the Reporting context: activity origins, report endings, and
//! the lines a session report shows.

use crate::fl;

use super::diagnostics::health_alert_title;
use super::LocalizedLabel;
use crate::domain::diagnostics::health::AlertPhase;
use crate::domain::outputs::output::OutputKind;
use crate::domain::outputs::output_result::OutputResult;
use crate::domain::reporting::activity::ActivityOrigin;
use crate::domain::reporting::session_report::{HealthPhase, ReportEndReason, ReportEvent};
use crate::infra::i18n::LANGUAGE_LOADER;

impl LocalizedLabel for ActivityOrigin {
    fn label(&self) -> String {
        match self {
            Self::Requested => fl!(LANGUAGE_LOADER, "workflow-activity-requested"),
            Self::Observed => fl!(LANGUAGE_LOADER, "workflow-activity-observed"),
            Self::Failed => fl!(LANGUAGE_LOADER, "workflow-activity-failed"),
            Self::Connection => fl!(LANGUAGE_LOADER, "workflow-activity-connection"),
        }
    }
}

impl LocalizedLabel for ReportEndReason {
    fn label(&self) -> String {
        match self {
            Self::Reconnected => fl!(LANGUAGE_LOADER, "obs-status-connecting"),
            Self::AppClosed => fl!(LANGUAGE_LOADER, "history-app-closed"),
            Self::ExitRequested => fl!(LANGUAGE_LOADER, "history-exit-requested"),
            Self::Disconnected => fl!(LANGUAGE_LOADER, "obs-status-disconnected"),
            Self::ConnectionError => fl!(LANGUAGE_LOADER, "obs-status-error"),
            Self::Other(text) => text.clone(),
        }
    }
}

impl LocalizedLabel for HealthPhase {
    fn label(&self) -> String {
        match self {
            Self::Active => AlertPhase::Active.label(),
            Self::Recovering => AlertPhase::Recovering.label(),
            Self::Unobserved => AlertPhase::Unobserved.label(),
        }
    }
}

/// One report event as a single line.
pub(crate) fn report_event_text(event: &ReportEvent) -> String {
    match event {
        ReportEvent::Activity(record) => fl!(
            LANGUAGE_LOADER,
            "reports-activity",
            origin = record.origin.label(),
            description = record.description.as_str()
        ),
        ReportEvent::Output(result) => output_event(result),
        ReportEvent::OutputAcknowledged { kind } => acknowledged_line(kind),
        ReportEvent::Scene { scene, .. } => fl!(
            LANGUAGE_LOADER,
            "reports-scene",
            scene = scene.clone().unwrap_or_else(unavailable)
        ),
        ReportEvent::Ended { reason } => {
            fl!(LANGUAGE_LOADER, "reports-ended", reason = reason.label())
        }
        ReportEvent::Health { kind, input, phase } => fl!(
            LANGUAGE_LOADER,
            "reports-health",
            title = health_alert_title(*kind, input.as_deref()),
            phase = recorded_phase(*phase)
        ),
    }
}

/// The time and collection heading above one event line.
pub(crate) fn report_record_heading(time: &str, collection: &str) -> String {
    fl!(
        LANGUAGE_LOADER,
        "reports-event-heading",
        time = time,
        collection = collection
    )
}

fn output_event(result: &OutputResult) -> String {
    let path = observed_host_path(result);
    let detail = result.detail.clone().unwrap_or_default();
    fl!(
        LANGUAGE_LOADER,
        "reports-output",
        has_path = i64::from(!path.is_empty()),
        has_detail = i64::from(!detail.is_empty()),
        status = result.status.label(),
        kind = result.kind.label(),
        path = path,
        detail = detail
    )
}

fn observed_host_path(result: &OutputResult) -> String {
    use crate::domain::outputs::output_result::OutputResultStatus;

    result
        .path
        .as_deref()
        .filter(|_| result.status == OutputResultStatus::Observed)
        .map(|path| fl!(LANGUAGE_LOADER, "output-results-host-path", path = path))
        .unwrap_or_default()
}

fn acknowledged_line(kind: &OutputKind) -> String {
    fl!(
        LANGUAGE_LOADER,
        "reports-output-acknowledged",
        status = fl!(LANGUAGE_LOADER, "output-results-acknowledged"),
        kind = kind.label()
    )
}

fn recorded_phase(phase: Option<HealthPhase>) -> String {
    match phase {
        Some(phase) => phase.label(),
        None => fl!(LANGUAGE_LOADER, "reports-alert-cleared"),
    }
}

fn unavailable() -> String {
    fl!(LANGUAGE_LOADER, "media-time-unavailable")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::kernel::scope::ProductionScope;
    use crate::domain::outputs::output_result::{
        OutputResult, OutputResultKind, OutputResultStatus,
    };
    use crate::domain::reporting::activity::ActivityRecord;
    use crate::domain::reporting::session_report::HealthAlertKind;

    fn result(
        status: OutputResultStatus,
        path: Option<&str>,
        detail: Option<&str>,
    ) -> OutputResult {
        OutputResult {
            id: 1,
            kind: OutputResultKind::ReplaySave,
            scope: ProductionScope {
                endpoint: "ws://host".into(),
                collection: "Show".into(),
            },
            status,
            requested_unix_ms: 0,
            updated_unix_ms: 0,
            path: path.map(str::to_owned),
            detail: detail.map(str::to_owned),
        }
    }

    #[test]
    fn output_lines_omit_empty_path_and_detail() {
        let kind = "Save replay";
        assert_eq!(
            output_event(&result(OutputResultStatus::Observed, None, None)),
            format!("Observed · {kind}")
        );
        assert_eq!(
            output_event(&result(OutputResultStatus::Observed, None, Some("gone"))),
            format!("Observed · {kind} · gone")
        );
        assert_eq!(
            output_event(&result(OutputResultStatus::Observed, Some("/tmp/a"), None)),
            format!("Observed · {kind} · OBS host path: /tmp/a")
        );
        assert_eq!(
            output_event(&result(
                OutputResultStatus::Observed,
                Some("/tmp/a"),
                Some("copied")
            )),
            format!("Observed · {kind} · OBS host path: /tmp/a copied")
        );
        assert_eq!(
            output_event(&result(OutputResultStatus::Requested, Some("/tmp/a"), None)),
            format!("Requested · {kind}"),
            "a path is evidence only after OBS reports the file"
        );
    }

    #[test]
    fn activity_and_health_lines_keep_their_parts() {
        let record = ActivityRecord {
            timestamp_unix_ms: 0,
            origin: ActivityOrigin::Observed,
            description: "scene changed".into(),
        };
        assert_eq!(
            report_event_text(&ReportEvent::Activity(record)),
            "Observed · scene changed"
        );
        assert_eq!(
            report_event_text(&ReportEvent::Health {
                kind: HealthAlertKind::NetworkDrops,
                input: None,
                phase: None,
            }),
            "Network frame drops · Alert cleared; recovery is not implied"
        );
        assert_eq!(
            report_record_heading("2023-11-14 22:13:20 UTC", "Show"),
            "2023-11-14 22:13:20 UTC · Show"
        );
    }
}

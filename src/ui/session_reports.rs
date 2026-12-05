//! Reviewable report snapshots with explicit, off-main-thread exports.

use super::{background_io, navigation::NavigationContext};
use crate::fl;
use crate::{
    domain::{
        outputs::output_result::{OutputResultKind, OutputResultStatus},
        reporting::{
            activity::ActivityOrigin,
            session_report::{
                HealthAlertKind, HealthPhase, ReportDocument, ReportEndReason, ReportEvent,
            },
        },
    },
    infra::i18n::LANGUAGE_LOADER,
    presentation::LocalizedLabel,
    storage::report_export::Format,
};
use adw::prelude::*;
use gtk4::{Box as GtkBox, Button, Label, Orientation};
use std::{
    cell::{Cell, RefCell},
    path::{Path, PathBuf},
    rc::Rc,
};

/// A failed export, kept with its snapshot so the close dialog can retry it.
struct ExportFailure {
    path: PathBuf,
    document: ReportDocument,
    format: Format,
    evidence: background_io::FailureEvidence,
}

thread_local! {
    static EXPORT_FAILURES: RefCell<Vec<ExportFailure>> = const { RefCell::new(Vec::new()) };
}

/// A successful export of `report_id` to `path` resolves its earlier failures.
fn resolve_exports(path: &Path, report_id: &str) {
    EXPORT_FAILURES.with(|failures| {
        failures.borrow_mut().retain(|failure| {
            let exported = failure.path == path && failure.document.report.id == report_id;
            if exported {
                background_io::resolve_failure(failure.evidence);
            }
            !exported
        })
    });
}

/// Rewrite every failed export from its kept snapshot, oldest first.
pub(super) fn retry_failed_exports() {
    let retries: Vec<_> = EXPORT_FAILURES.with(|failures| {
        failures
            .borrow()
            .iter()
            .map(|failure| {
                (
                    failure.path.clone(),
                    failure.document.clone(),
                    failure.format,
                )
            })
            .collect()
    });
    for (path, document, format) in retries {
        background_io::run_serialized(
            background_io::SerialLane::ReportExports,
            move || {
                let result = crate::storage::report_export::write(&path, &document, format);
                (result, path, document.report.id)
            },
            |(result, path, report_id)| match result {
                Ok(()) => resolve_exports(&path, &report_id),
                // The unresolved ticket keeps the close barrier failing.
                Err(error) => tracing::warn!(%error, "retrying a session report export failed"),
            },
        );
    }
}

fn label(value: &str) -> Label {
    Label::builder()
        .label(value)
        .wrap(true)
        .wrap_mode(gtk4::pango::WrapMode::WordChar)
        .width_chars(1)
        .xalign(0.0)
        .selectable(true)
        .build()
}

fn control(value: &str) -> Button {
    let button = Button::new();
    let text = label(value);
    text.set_selectable(false);
    button.set_child(Some(&text));
    button
}

/// Unchecked by default: identifying values leave the machine only on opt-in.
fn include_toggle(caption: &str, name: &str) -> gtk4::CheckButton {
    let check = gtk4::CheckButton::new();
    let text = label(caption);
    text.set_selectable(false);
    check.set_child(Some(&text));
    check.set_widget_name(name);
    check
}

/// The snapshot as the operator chose to share it.
fn shared_copy(
    document: &ReportDocument,
    include_endpoint: &gtk4::CheckButton,
    include_paths: &gtk4::CheckButton,
) -> ReportDocument {
    let mut shared = document.clone();
    // Paths first: endpoint redaction rewrites any host a path quotes, and
    // the rewritten path would no longer match.
    if !include_paths.is_active() {
        shared.redact_host_paths();
    }
    if !include_endpoint.is_active() {
        shared.redact_endpoint();
    }
    shared
}

fn date(ms: u64) -> String {
    glib::DateTime::from_unix_utc((ms / 1_000).min(i64::MAX as u64) as i64)
        .and_then(|date| date.format("%Y-%m-%d %H:%M:%S UTC"))
        .map(|value| value.to_string())
        .unwrap_or_else(|_| fl!(LANGUAGE_LOADER, "media-time-unavailable"))
}

fn origin(value: ActivityOrigin) -> String {
    match value {
        ActivityOrigin::Requested => fl!(LANGUAGE_LOADER, "workflow-activity-requested"),
        ActivityOrigin::Observed => fl!(LANGUAGE_LOADER, "workflow-activity-observed"),
        ActivityOrigin::Failed => fl!(LANGUAGE_LOADER, "workflow-activity-failed"),
        ActivityOrigin::Connection => fl!(LANGUAGE_LOADER, "workflow-activity-connection"),
    }
}

/// Each code reads as the label reports stored before the codes existed;
/// legacy text shows as it was stored.
fn end_reason(reason: &ReportEndReason) -> String {
    match reason {
        ReportEndReason::Reconnected => fl!(LANGUAGE_LOADER, "obs-status-connecting"),
        ReportEndReason::AppClosed => fl!(LANGUAGE_LOADER, "history-app-closed"),
        ReportEndReason::ExitRequested => fl!(LANGUAGE_LOADER, "history-exit-requested"),
        ReportEndReason::Disconnected => fl!(LANGUAGE_LOADER, "obs-status-disconnected"),
        ReportEndReason::ConnectionError => fl!(LANGUAGE_LOADER, "obs-status-error"),
        ReportEndReason::Other(text) => text.clone(),
    }
}

fn event_text(event: &ReportEvent) -> String {
    let unknown = || fl!(LANGUAGE_LOADER, "media-time-unavailable");
    match event {
        ReportEvent::Activity(record) => {
            format!("{} · {}", origin(record.origin), record.description)
        }
        ReportEvent::Output(result) => {
            let kind = match result.kind {
                OutputResultKind::ReplaySave => fl!(LANGUAGE_LOADER, "control-replay-save"),
                OutputResultKind::RecordingStop => {
                    fl!(LANGUAGE_LOADER, "output-results-record-stop")
                }
                OutputResultKind::RecordingSplit => fl!(LANGUAGE_LOADER, "control-split"),
                OutputResultKind::RecordingChapter => fl!(LANGUAGE_LOADER, "control-chapter"),
            };
            let status = match result.status {
                OutputResultStatus::Requested => origin(ActivityOrigin::Requested),
                OutputResultStatus::Acknowledged => {
                    fl!(LANGUAGE_LOADER, "output-results-acknowledged")
                }
                OutputResultStatus::Observed => origin(ActivityOrigin::Observed),
                OutputResultStatus::Failed => origin(ActivityOrigin::Failed),
                OutputResultStatus::Unconfirmed => {
                    fl!(LANGUAGE_LOADER, "output-results-unconfirmed")
                }
            };
            let path = result
                .path
                .as_ref()
                .filter(|_| result.status == OutputResultStatus::Observed)
                .map(|path| {
                    fl!(
                        LANGUAGE_LOADER,
                        "output-results-host-path",
                        path = path.as_str()
                    )
                })
                .unwrap_or_default();
            format!(
                "{status} · {kind} · {path} {}",
                result.detail.as_deref().unwrap_or_default()
            )
        }
        ReportEvent::OutputAcknowledged { kind } => format!(
            "{} · {}",
            fl!(LANGUAGE_LOADER, "output-results-acknowledged"),
            kind.label()
        ),
        ReportEvent::Scene { scene, .. } => fl!(
            LANGUAGE_LOADER,
            "reports-scene",
            scene = scene.clone().unwrap_or_else(unknown)
        ),
        ReportEvent::Ended { reason } => fl!(
            LANGUAGE_LOADER,
            "reports-ended",
            reason = end_reason(reason)
        ),
        ReportEvent::Health { kind, input, phase } => {
            let input = || input.clone().unwrap_or_else(unknown);
            let title = match kind {
                HealthAlertKind::ConnectionLost => fl!(LANGUAGE_LOADER, "health-connection-lost"),
                HealthAlertKind::StreamStopped => fl!(LANGUAGE_LOADER, "health-stream-stopped"),
                HealthAlertKind::RecordStopped => fl!(LANGUAGE_LOADER, "health-record-stopped"),
                HealthAlertKind::NetworkDrops => fl!(LANGUAGE_LOADER, "health-network"),
                HealthAlertKind::RenderOverload => fl!(LANGUAGE_LOADER, "health-render"),
                HealthAlertKind::EncoderOverload => fl!(LANGUAGE_LOADER, "health-encoder"),
                HealthAlertKind::LowDisk => fl!(LANGUAGE_LOADER, "health-disk"),
                HealthAlertKind::AudioSilence => {
                    fl!(LANGUAGE_LOADER, "health-audio-silence", input = input())
                }
                HealthAlertKind::AudioClipping => {
                    fl!(LANGUAGE_LOADER, "health-audio-clipping", input = input())
                }
            };
            let phase = match phase {
                Some(HealthPhase::Active) => fl!(LANGUAGE_LOADER, "health-active"),
                Some(HealthPhase::Recovering) => fl!(LANGUAGE_LOADER, "health-recovering"),
                Some(HealthPhase::Unobserved) => fl!(LANGUAGE_LOADER, "health-unobserved"),
                None => fl!(LANGUAGE_LOADER, "reports-alert-cleared"),
            };
            format!("{title} · {phase}")
        }
    }
}

fn summary(document: &ReportDocument) -> String {
    let report = &document.report;
    let unknown = || fl!(LANGUAGE_LOADER, "media-time-unavailable");
    fl!(
        LANGUAGE_LOADER,
        "reports-summary",
        start = date(report.started_unix_ms),
        end = report
            .ended_unix_ms
            .map(date)
            .unwrap_or_else(|| if report.interrupted {
                fl!(LANGUAGE_LOADER, "reports-interrupted")
            } else {
                fl!(LANGUAGE_LOADER, "reports-current")
            }),
        connection = report
            .connection_name
            .as_deref()
            .unwrap_or(&report.connection_id),
        endpoint = report.endpoint.as_str(),
        events = report.events.len().to_string(),
        omitted = report.omitted_events.to_string(),
        gaps = report.activity_gaps.to_string(),
        samples = report.samples_seen.to_string(),
        kept = report.samples.len().to_string(),
        cpu = report
            .peak_cpu_percent
            .map(|value| format!("{value:.1}%"))
            .unwrap_or_else(unknown),
        fps = report
            .minimum_fps
            .map(|value| format!("{value:.1}"))
            .unwrap_or_else(unknown),
        bookmarks = document.bookmarks.len().to_string()
    )
}

fn body(document: &ReportDocument) -> String {
    let unknown = || fl!(LANGUAGE_LOADER, "media-time-unavailable");
    let mut lines = vec![fl!(LANGUAGE_LOADER, "reports-view-limit")];
    for record in document.report.events.iter().rev().take(150) {
        lines.push(format!(
            "{} · {}\n{}",
            date(record.timestamp_unix_ms),
            record.collection.clone().unwrap_or_else(unknown),
            event_text(&record.event)
        ));
    }
    lines.push(fl!(LANGUAGE_LOADER, "bookmarks-title"));
    for note in document.bookmarks.iter().rev().take(50) {
        lines.push(format!(
            "{}\n{}",
            note.name,
            super::bookmarks::describe(note)
        ));
    }
    lines.join("\n\n")
}

pub(crate) fn button(nav: NavigationContext) -> Button {
    let button = control(&fl!(LANGUAGE_LOADER, "reports-title"));
    button.connect_clicked(move |button| {
        if let Some(parent) = button.root().and_downcast::<gtk4::Window>() {
            show(&parent, &nav);
        }
    });
    button
}

pub(super) fn show(parent: &gtk4::Window, nav: &NavigationContext) {
    let window = adw::Window::builder()
        .title(fl!(LANGUAGE_LOADER, "reports-title"))
        .transient_for(parent)
        .default_width(720)
        .default_height(650)
        .build();
    window.set_widget_name("reports-window");
    if let Some(app) = parent.application() {
        window.set_application(Some(&app));
    }
    let alive = Rc::new(Cell::new(true));
    window.connect_close_request({
        let alive = alive.clone();
        move |_| {
            alive.set(false);
            glib::Propagation::Proceed
        }
    });
    let outer = GtkBox::new(Orientation::Vertical, 0);
    outer.append(&adw::HeaderBar::new());
    let content = GtkBox::new(Orientation::Vertical, 12);
    content.set_margin_start(16);
    content.set_margin_end(16);
    content.set_margin_top(16);
    content.set_margin_bottom(16);
    content.append(&label(&fl!(LANGUAGE_LOADER, "reports-policy")));
    content.append(&super::report_history::open_button(nav.clone()));
    let actions = gtk4::FlowBox::builder()
        .selection_mode(gtk4::SelectionMode::None)
        .min_children_per_line(1)
        .max_children_per_line(3)
        .row_spacing(6)
        .column_spacing(6)
        .build();
    let previous = control(&fl!(LANGUAGE_LOADER, "reports-previous"));
    let next = control(&fl!(LANGUAGE_LOADER, "reports-next"));
    let refresh = control(&fl!(LANGUAGE_LOADER, "reports-refresh"));
    let json = control(&fl!(LANGUAGE_LOADER, "reports-export-json"));
    let csv = control(&fl!(LANGUAGE_LOADER, "reports-export-csv"));
    for button in [&previous, &next, &refresh, &json, &csv] {
        super::insert_compact_flow_child(&actions, button);
    }
    for (button, name) in [
        (&previous, "reports-previous"),
        (&next, "reports-next"),
        (&refresh, "reports-refresh"),
        (&json, "reports-json"),
        (&csv, "reports-csv"),
    ] {
        button.set_widget_name(name);
    }
    content.append(&actions);
    let include_endpoint = include_toggle(
        &fl!(LANGUAGE_LOADER, "reports-include-endpoint"),
        "reports-include-endpoint",
    );
    let include_paths = include_toggle(
        &fl!(LANGUAGE_LOADER, "reports-include-paths"),
        "reports-include-paths",
    );
    content.append(&include_endpoint);
    content.append(&include_paths);
    let title = label("");
    title.set_widget_name("reports-summary");
    content.append(&title);
    let status = label("");
    content.append(&status);
    let text = label("");
    text.set_widget_name("reports-body");
    content.append(&text);
    let scroll = gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .vexpand(true)
        .child(&content)
        .build();
    outer.append(&scroll);
    window.set_content(Some(&outer));
    let selected = Rc::new(RefCell::new(None::<String>));
    let snapshot = Rc::new(RefCell::new(None::<ReportDocument>));
    let render: Rc<dyn Fn(i32)> = Rc::new({
        let nav = nav.clone();
        let selected = selected.clone();
        let snapshot = snapshot.clone();
        let alive = alive.clone();
        let previous = previous.downgrade();
        let next = next.downgrade();
        let json = json.downgrade();
        let csv = csv.downgrade();
        move |step| {
            if !alive.get() {
                return;
            }
            let (Some(previous), Some(next), Some(json), Some(csv)) = (
                previous.upgrade(),
                next.upgrade(),
                json.upgrade(),
                csv.upgrade(),
            ) else {
                return;
            };
            let mut state = nav.state.borrow_mut();
            state.collect_report(crate::infra::clock::Now::capture());
            let entries = state.report_list();
            let index = selected
                .borrow()
                .as_ref()
                .and_then(|id| entries.iter().position(|report| &report.id == id))
                .unwrap_or_else(|| entries.len().saturating_sub(1));
            let index =
                (index as i32 + step).clamp(0, entries.len().saturating_sub(1) as i32) as usize;
            previous.set_sensitive(index > 0);
            next.set_sensitive(index + 1 < entries.len());
            let document = entries.get(index).map(|report| ReportDocument {
                report: (*report).clone(),
                bookmarks: report.bookmarks(&state.bookmarks.archive.entries),
            });
            json.set_sensitive(document.is_some());
            csv.set_sensitive(document.is_some());
            if let Some(document) = &document {
                *selected.borrow_mut() = Some(document.report.id.clone());
                title.set_text(&summary(document));
                text.set_text(&body(document));
            } else {
                title.set_text(&fl!(LANGUAGE_LOADER, "reports-empty"));
                text.set_text("");
            }
            *snapshot.borrow_mut() = document;
        }
    });
    for (button, step) in [(previous, -1), (next, 1), (refresh, 0)] {
        let render = render.clone();
        button.connect_clicked(move |_| render(step));
    }
    let busy = Rc::new(Cell::new(false));
    for (button, format) in [(json, Format::Json), (csv, Format::Csv)] {
        let snapshot = snapshot.clone();
        let status = status.clone();
        let alive = alive.clone();
        let busy = busy.clone();
        let window = window.downgrade();
        let include_endpoint = include_endpoint.downgrade();
        let include_paths = include_paths.downgrade();
        button.connect_clicked(move |_| {
            if !alive.get() || busy.get() {
                return;
            }
            let (Some(window), Some(include_endpoint), Some(include_paths)) = (
                window.upgrade(),
                include_endpoint.upgrade(),
                include_paths.upgrade(),
            ) else {
                return;
            };
            let Some(document) = snapshot
                .borrow()
                .as_ref()
                .map(|document| shared_copy(document, &include_endpoint, &include_paths))
            else {
                return;
            };
            export(
                &window,
                document,
                format,
                &status,
                alive.clone(),
                busy.clone(),
            );
        });
    }
    render(0);
    window.present();
}

fn export(
    parent: &adw::Window,
    document: ReportDocument,
    format: Format,
    status: &Label,
    alive: Rc<Cell<bool>>,
    busy: Rc<Cell<bool>>,
) {
    busy.set(true);
    let dialog = gtk4::FileDialog::builder()
        .title(fl!(LANGUAGE_LOADER, "reports-title"))
        .modal(true)
        .build();
    dialog.set_initial_name(Some(&format!(
        "scenedeck-session-{}.{}",
        document.report.id,
        format.extension()
    )));
    let status = status.clone();
    dialog.save(Some(parent), gio::Cancellable::NONE, move |result| {
        if !alive.get() {
            busy.set(false);
            return;
        }
        let file = match result {
            Ok(file) => file,
            Err(error) => {
                busy.set(false);
                if !error.matches(gtk4::DialogError::Dismissed)
                    && !error.matches(gtk4::DialogError::Cancelled)
                    && !error.matches(gio::IOErrorEnum::Cancelled)
                {
                    status.set_text(&fl!(
                        LANGUAGE_LOADER,
                        "reports-export-error",
                        error = error.to_string()
                    ));
                }
                return;
            }
        };
        let Some(path) = file.path() else {
            busy.set(false);
            status.set_text(&fl!(LANGUAGE_LOADER, "inventory-export-no-file"));
            return;
        };
        export_to_path(path, document, format, status, busy);
    });
}

fn export_to_path(
    path: std::path::PathBuf,
    document: ReportDocument,
    format: Format,
    status: Label,
    busy: Rc<Cell<bool>>,
) {
    busy.set(true);
    let display = path.display().to_string();
    status.set_text(&fl!(LANGUAGE_LOADER, "reports-exporting"));
    background_io::run_serialized(
        background_io::SerialLane::ReportExports,
        move || {
            let result = crate::storage::report_export::write(&path, &document, format);
            (result, path, document)
        },
        move |(result, path, document)| {
            busy.set(false);
            match result {
                Ok(()) => {
                    resolve_exports(&path, &document.report.id);
                    status.set_text(&fl!(LANGUAGE_LOADER, "reports-exported", path = display));
                }
                Err(error) => {
                    EXPORT_FAILURES.with(|failures| {
                        failures.borrow_mut().push(ExportFailure {
                            path,
                            document,
                            format,
                            evidence: background_io::record_failure(),
                        })
                    });
                    status.set_text(&fl!(
                        LANGUAGE_LOADER,
                        "reports-export-error",
                        error = error.to_string()
                    ));
                }
            }
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::connection::server_info::ConnectionInfo;
    use crate::domain::connection::status::ObsStatus;
    use crate::infra::clock::Now;
    use crate::ui::{
        preflight::tests::{find, window},
        test_support::{navigation, pump, pump_until},
    };
    use std::time::Duration;

    fn connect(nav: &NavigationContext, name: &str) {
        let mut state = nav.state.borrow_mut();
        state.apply_connected(
            ConnectionInfo {
                connection_id: name.into(),
                endpoint: "fixture:4455".into(),
                obs_version: "fixture".into(),
                websocket_version: "5".into(),
                capabilities: Default::default(),
                supported_image_formats: Vec::new(),
            },
            Now::fixture(0),
        );
        state.scene_collections.current = Some("Interview".into());
        state.scene_inventory.current_id = Some("Camera <b>literal</b>".into());
        state
            .capture_bookmark("Topic one", Now::fixture(50))
            .unwrap();
        state.collect_report(Now::fixture(60));
    }

    #[test]
    #[ignore = "requires isolated GTK and temporary XDG files"]
    fn native_reports_snapshot_navigation_export_retry_and_narrow_layout() {
        crate::ui::native_test!(|| {
            crate::infra::i18n::init(
                crate::domain::appearance::language::Language::Uk.locale_tag(),
            );
            gtk4::Settings::default()
                .unwrap()
                .set_gtk_font_name(Some("Sans 22"));
            let (nav, stack, _runtime, events) = navigation();
            let parent = adw::Window::builder()
                .default_width(360)
                .default_height(600)
                .build();
            parent.set_content(Some(&stack));
            parent.present();
            assert!(super::super::action_catalog::execute(
                &nav,
                &super::super::action_catalog::CatalogAction::Reports
            ));
            let dialog = window("reports-window");
            dialog.set_default_size(360, 600);
            pump(Duration::from_millis(100));
            assert!(!find(&dialog, "reports-json").is_sensitive());
            connect(&nav, "First");
            let refresh = find(&dialog, "reports-refresh")
                .downcast::<Button>()
                .unwrap();
            refresh.emit_clicked();
            let title = find(&dialog, "reports-summary")
                .downcast::<Label>()
                .unwrap();
            let text = find(&dialog, "reports-body").downcast::<Label>().unwrap();
            assert!(title.text().contains("First"));
            assert!(text.text().contains("<b>literal</b>"));
            assert!(!text.uses_markup());
            nav.state
                .borrow_mut()
                .reset_obs_session(ObsStatus::Disconnected, Now::fixture(0));
            connect(&nav, "Second");
            assert!(
                title.text().contains("First"),
                "snapshot remains stable until refresh"
            );
            refresh.emit_clicked();
            assert!(
                title.text().contains("First"),
                "refresh preserves the selected session"
            );
            find(&dialog, "reports-next")
                .downcast::<Button>()
                .unwrap()
                .emit_clicked();
            assert!(title.text().contains("Second"));
            find(&dialog, "reports-previous")
                .downcast::<Button>()
                .unwrap()
                .emit_clicked();
            assert!(title.text().contains("First"));
            assert!(dialog.measure(Orientation::Horizontal, -1).0 <= 360);
            assert!(dialog.measure(Orientation::Vertical, 360).0 <= 600);
            let document = {
                let state = nav.state.borrow();
                let report = state.reports.entries[0].clone();
                ReportDocument {
                    bookmarks: report.bookmarks(&state.bookmarks.archive.entries),
                    report,
                }
            };
            let path = crate::storage::xdg::bookmarks_path().with_file_name("report-custom.txt");
            std::fs::create_dir_all(&path).unwrap();
            let busy = Rc::new(Cell::new(false));
            let status = label("");
            export_to_path(
                path.clone(),
                document.clone(),
                Format::Json,
                status.clone(),
                busy.clone(),
            );
            assert!(pump_until(Duration::from_secs(4), || !busy.get()));
            assert_eq!(EXPORT_FAILURES.with(|failures| failures.borrow().len()), 1);
            assert_ne!(status.text(), fl!(LANGUAGE_LOADER, "reports-exporting"));
            std::fs::remove_dir(&path).unwrap();
            export_to_path(
                path.clone(),
                document,
                Format::Json,
                status.clone(),
                busy.clone(),
            );
            assert!(pump_until(Duration::from_secs(4), || !busy.get()));
            assert!(EXPORT_FAILURES.with(|failures| failures.borrow().is_empty()));
            let saved: ReportDocument =
                serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            assert_eq!(saved.report.connection_id, "First");
            assert_eq!(saved.bookmarks[0].name, "Topic one");
            assert!(saved.report.ended_unix_ms.is_some());
            assert!(
                events.try_iter().next().is_none(),
                "reports must not issue OBS commands"
            );
            dialog.close();
            let before = title.text();
            refresh.emit_clicked();
            assert_eq!(title.text(), before);
            parent.close();
        });
    }

    #[test]
    #[ignore = "requires isolated GTK and temporary XDG files"]
    fn native_report_export_leaves_out_endpoint_and_paths_unless_included() {
        use crate::domain::test_support::session_report::{
            identifying_document, ENDPOINT, HOST_PATH,
        };
        crate::ui::native_test!(|| {
            let (nav, stack, _runtime, _events) = navigation();
            let parent = adw::Window::builder().build();
            parent.set_content(Some(&stack));
            parent.present();
            assert!(super::super::action_catalog::execute(
                &nav,
                &super::super::action_catalog::CatalogAction::Reports
            ));
            let dialog = window("reports-window");
            let toggle = |name| find(&dialog, name).downcast::<gtk4::CheckButton>().unwrap();
            let include_endpoint = toggle("reports-include-endpoint");
            let include_paths = toggle("reports-include-paths");
            let document = identifying_document();

            let shared = shared_copy(&document, &include_endpoint, &include_paths);
            let text = serde_json::to_string(&shared).unwrap();
            assert!(!text.contains(ENDPOINT), "{text}");
            assert!(!text.contains(HOST_PATH), "{text}");

            include_endpoint.set_active(true);
            include_paths.set_active(true);
            let shared = shared_copy(&document, &include_endpoint, &include_paths);
            assert_eq!(shared.report, document.report);
            assert_eq!(shared.bookmarks, document.bookmarks);
            dialog.close();
            parent.close();
        });
    }

    #[test]
    #[ignore = "requires isolated GTK and temporary XDG files"]
    fn native_close_retry_rewrites_a_failed_export_from_its_snapshot() {
        crate::ui::native_test!(|| {
            let (nav, _stack, _runtime, _events) = navigation();
            connect(&nav, "Retried");
            let document = nav.read(|state| {
                let report = state.reports.entries[0].clone();
                ReportDocument {
                    bookmarks: report.bookmarks(&state.bookmarks.archive.entries),
                    report,
                }
            });
            let path = crate::storage::xdg::bookmarks_path().with_file_name("report-retry.json");
            std::fs::create_dir_all(&path).unwrap();
            let busy = Rc::new(Cell::new(false));
            export_to_path(
                path.clone(),
                document,
                Format::Json,
                label(""),
                busy.clone(),
            );
            assert!(pump_until(Duration::from_secs(4), || !busy.get()));
            assert_eq!(EXPORT_FAILURES.with(|failures| failures.borrow().len()), 1);

            std::fs::remove_dir(&path).unwrap();
            crate::ui::persist::retry_all_durable_writes(&std::rc::Weak::new());
            assert!(pump_until(Duration::from_secs(4), || {
                EXPORT_FAILURES.with(|failures| failures.borrow().is_empty())
            }));
            let saved: ReportDocument =
                serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            assert_eq!(saved.report.connection_id, "Retried");
        });
    }
}

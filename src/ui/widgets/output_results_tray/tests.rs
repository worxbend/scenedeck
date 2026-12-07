//! Native rendering of each output result state. OBS-sourced endpoint,
//! collection, detail and host path stay literal text, never markup.

use crate::domain::kernel::scope::ProductionScope;
use crate::domain::outputs::output_result::{OutputResultKind, OutputResults};
use crate::fl;
use crate::infra::clock::Now;
use crate::infra::i18n::LANGUAGE_LOADER;
use crate::ui::test_support;
use gtk4::prelude::*;

const NOW_MS: u64 = 1_764_806_400_000;
const AN_HOUR_MS: u64 = 60 * 60 * 1000;
const SCOPE_ROW: &str = "ws://studio-<b>host</b>:4455 · Show & <Tell>";
const SEPARATOR: &str = "---";

fn scope() -> ProductionScope {
    ProductionScope {
        endpoint: "ws://studio-<b>host</b>:4455".into(),
        collection: "Show & <Tell>".into(),
    }
}

/// Seed the session's output results and build the tray around them.
fn tray(seed: impl FnOnce(&mut OutputResults)) -> gtk4::Expander {
    let (nav, _stack, _runtime, _events) = test_support::navigation();
    seed(&mut nav.state.borrow_mut().workspace.output_results);
    super::build(&nav)
        .downcast::<gtk4::Expander>()
        .expect("tray is an expander")
}

fn outline(tray: &gtk4::Expander) -> Vec<String> {
    let mut outline = Vec::new();
    outline_rows(&tray.child().expect("tray content"), &mut outline);
    outline
}

/// One entry per row part in order: a label's text, a button's tooltip in
/// brackets, and `---` per separator. Fails if any label renders markup.
fn outline_rows(widget: &gtk4::Widget, outline: &mut Vec<String>) {
    if let Some(label) = widget.downcast_ref::<gtk4::Label>() {
        assert!(!label.uses_markup(), "{:?} renders markup", label.text());
        outline.push(without_clock(&label.text()));
        return;
    }
    if let Some(button) = widget.downcast_ref::<gtk4::Button>() {
        outline.push(format!("[{}]", button.tooltip_text().unwrap_or_default()));
        return;
    }
    if widget.is::<gtk4::Separator>() {
        outline.push(SEPARATOR.into());
        return;
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        outline_rows(&current, outline);
        child = current.next_sibling();
    }
}

/// A title starts with the local wall-clock time, which depends on the time
/// zone; keep the `HH:MM:SS` shape and drop the digits.
fn without_clock(text: &str) -> String {
    let Some((clock, rest)) = text.split_once('\u{00b7}') else {
        return text.to_owned();
    };
    let clock = clock.trim_end();
    let rest = rest.trim_start();
    if is_clock(clock) {
        format!("HH:MM:SS · {rest}")
    } else {
        text.to_owned()
    }
}

fn is_clock(text: &str) -> bool {
    text.len() == 8
        && text.char_indices().all(|(index, character)| match index {
            2 | 5 => character == ':',
            _ => character.is_ascii_digit(),
        })
}

fn title(kind: String, status: String) -> String {
    format!("HH:MM:SS · {kind} · {status}")
}

fn note() -> String {
    fl!(LANGUAGE_LOADER, "output-results-detail")
}

#[test]
#[ignore = "requires a native GTK display"]
fn native_requested_result_renders_title_and_scope_without_path() {
    crate::ui::native_test!(|| {
        let tray = tray(|results| {
            results.request(OutputResultKind::ReplaySave, scope(), Now::fixture(NOW_MS));
        });
        assert_eq!(
            outline(&tray),
            [
                note(),
                title(
                    fl!(LANGUAGE_LOADER, "control-replay-save"),
                    fl!(LANGUAGE_LOADER, "workflow-activity-requested"),
                ),
                SCOPE_ROW.into(),
                SEPARATOR.into(),
            ]
        );
    });
}

#[test]
#[ignore = "requires a native GTK display"]
fn native_observed_result_renders_literal_host_path_and_copies_it() {
    crate::ui::native_test!(|| {
        let path = "/obs/<b>replay</b> & <i>take</i>.mkv";
        let tray = tray(|results| {
            results.observe(
                OutputResultKind::ReplaySave,
                scope(),
                Some(path.into()),
                NOW_MS,
            );
        });
        assert_eq!(
            outline(&tray),
            [
                note(),
                title(
                    fl!(LANGUAGE_LOADER, "control-replay-save"),
                    fl!(LANGUAGE_LOADER, "workflow-activity-observed"),
                ),
                SCOPE_ROW.into(),
                fl!(LANGUAGE_LOADER, "output-results-host-path", path = path),
                format!("[{}]", fl!(LANGUAGE_LOADER, "output-results-copy-path")),
                SEPARATOR.into(),
            ]
        );
        // A collapsed expander keeps its child outside the widget tree.
        let content = tray.child().expect("tray content");
        let copy = test_support::find_where(&content, |widget| widget.is::<gtk4::Button>())
            .and_downcast::<gtk4::Button>()
            .expect("copy button");
        copy.emit_clicked();
        let copied = copy
            .clipboard()
            .content()
            .expect("local clipboard content")
            .value(glib::Type::STRING)
            .expect("clipboard text");
        assert_eq!(copied.get::<String>().expect("string value"), path);
    });
}

#[test]
#[ignore = "requires a native GTK display"]
fn native_failed_result_renders_literal_obs_detail() {
    crate::ui::native_test!(|| {
        let detail = "<span foreground=\"red\">Unsupported</span> & <b>format</b>";
        let tray = tray(|results| {
            let id = results.request(
                OutputResultKind::RecordingSplit,
                scope(),
                Now::fixture(NOW_MS),
            );
            results.fail(id, detail.into(), NOW_MS + 1);
        });
        assert_eq!(
            outline(&tray),
            [
                note(),
                title(
                    fl!(LANGUAGE_LOADER, "control-split"),
                    fl!(LANGUAGE_LOADER, "workflow-activity-failed"),
                ),
                SCOPE_ROW.into(),
                detail.into(),
                SEPARATOR.into(),
            ]
        );
    });
}

#[test]
#[ignore = "requires a native GTK display"]
fn native_expired_request_renders_unconfirmed_without_path() {
    crate::ui::native_test!(|| {
        let tray = tray(|results| {
            let id = results.request(
                OutputResultKind::RecordingChapter,
                scope(),
                Now::fixture(NOW_MS),
            );
            results.acknowledge(id, NOW_MS + 1);
            assert!(results.expire(Now::fixture(NOW_MS + AN_HOUR_MS)));
        });
        assert_eq!(
            outline(&tray),
            [
                note(),
                title(
                    fl!(LANGUAGE_LOADER, "control-chapter"),
                    fl!(LANGUAGE_LOADER, "output-results-unconfirmed"),
                ),
                SCOPE_ROW.into(),
                SEPARATOR.into(),
            ]
        );
    });
}

#[test]
#[ignore = "requires a native GTK display"]
fn native_unrepresentable_time_uses_the_stats_placeholder() {
    crate::ui::native_test!(|| {
        let tray = tray(|results| {
            let id = results.request(OutputResultKind::ReplaySave, scope(), Now::fixture(NOW_MS));
            results.fail(id, "detail".into(), u64::MAX);
        });
        let placeholder = fl!(LANGUAGE_LOADER, "stats-value-placeholder");
        assert!(
            outline(&tray).iter().any(|row| row.contains(&placeholder)),
            "{placeholder}"
        );
    });
}

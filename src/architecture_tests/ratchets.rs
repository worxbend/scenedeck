//! Ratchets: counts that may fall but never rise.
//!
//! Each ceiling equals today's count, exactly. A change that lowers a
//! count lowers its ceiling in the same commit, or the ratchet fails; a
//! ceiling never goes up. A file missing from a table may not gain a match,
//! and a row whose file or function is gone, renamed or emptied fails until
//! it goes.

use std::path::PathBuf;

use super::scanner::{
    function_budget, inline_test_module_lines, line_budget, line_count, ratchet, size_budget,
    source_files, src_root, test_source_files, violation_ratchet, Budget, Forbidden,
};

/// A new or unlisted file may hold at most this many production lines.
const PRODUCTION_LINE_CAP: usize = 800;

/// Files already over the cap. Each split lowers its entry or removes it.
const OVERSIZED_FILES: &[(&str, usize)] = &[
    ("controller/state.rs", 1079),
    ("obs/client.rs", 865),
    ("ui/pages/inventory.rs", 1505),
    ("ui/pages/live.rs", 859),
    ("ui/pages/mixer.rs", 1170),
    ("ui/pages/settings.rs", 821),
    ("ui/pages/stats.rs", 842),
    ("ui/widgets/audio_card.rs", 883),
    ("ui/widgets/operating_panel.rs", 1464),
    ("ui/window.rs", 1492),
];

/// Production files stay small enough to read in one sitting.
///
/// Only shipped lines count: a test-only item does not, wherever it sits,
/// so moving tests out never looks like progress and adding them never
/// looks like growth.
#[test]
fn production_files_stay_within_budget() {
    let offenders = line_budget("", OVERSIZED_FILES, PRODUCTION_LINE_CAP);

    assert!(
        offenders.is_empty(),
        "Split the file instead of raising its ceiling, and lower a ceiling \
         to the count it reports. Unlisted files are capped at \
         {PRODUCTION_LINE_CAP} production lines:\n{}",
        offenders.join("\n")
    );
}

/// A new or unlisted production function may span at most this many lines.
const FUNCTION_LINE_CAP: usize = 80;

/// Production functions already over the cap, keyed `file::name` as
/// `function_lines` names them. Each extraction lowers its entry or removes
/// it.
const OVERSIZED_FUNCTIONS: &[(&str, usize)] = &[
    ("app.rs::run", 96),
    ("app.rs::show_persistence_close_failure", 86),
    ("controller/app_controller.rs::AppController::handle", 99),
    (
        "controller/output_controller.rs::OutputController::set_output",
        116,
    ),
    ("controller/refresh_controller.rs::run_event_loop", 182),
    (
        "controller/session_controller.rs::SessionController::disconnect",
        87,
    ),
    ("controller/state.rs::AppState::apply_output_event", 114),
    (
        "controller/state/session_reports.rs::AppState::collect_report",
        129,
    ),
    ("controller/workspace.rs::WorkspaceController::request", 179),
    ("controller/workspace.rs::read_observation", 118),
    ("controller/workspace/audio_presets.rs::apply_input", 151),
    ("obs/audio.rs::ObsClient::get_scene_audio_inputs", 88),
    (
        "obs/client.rs::ObsClient::execute_control_with_identity_if",
        283,
    ),
    ("obs/client.rs::ObsClient::get_source_detail", 126),
    ("obs/mapper.rs::map_event", 95),
    ("obs/operator_inputs.rs::ObsClient::get_operator_inputs", 92),
    ("obs/sources.rs::ObsClient::scan_source_paths", 94),
    (
        "storage/registry/identity.rs::SceneRegistry::reconcile_scenes",
        92,
    ),
    ("storage/report_export.rs::csv", 117),
    ("ui/action_shortcuts.rs::editor", 179),
    ("ui/action_shortcuts.rs::show", 205),
    ("ui/audio_presets.rs::Editor::render", 186),
    ("ui/audio_presets.rs::show", 188),
    ("ui/bookmarks.rs::show", 213),
    ("ui/command_palette.rs::build", 254),
    ("ui/event_reconciliation.rs::complete_workspace", 132),
    ("ui/global_shortcuts.rs::controls", 87),
    ("ui/global_shortcuts.rs::start", 144),
    ("ui/health_alerts.rs::show", 129),
    ("ui/health_alerts/audio_editor.rs::show", 178),
    ("ui/hotkeys.rs::install", 87),
    ("ui/operator_picker.rs::ActionPicker::new", 106),
    (
        "ui/operator_picker.rs::ActionPicker::refresh_with_selection",
        105,
    ),
    ("ui/pages/doctor.rs::populate", 124),
    ("ui/pages/graph.rs::GraphModel::build", 86),
    ("ui/pages/graph.rs::populate", 159),
    ("ui/pages/inventory.rs::build_scene_options", 142),
    ("ui/pages/inventory.rs::build_scene_row", 98),
    ("ui/pages/inventory.rs::build_stale_group", 86),
    ("ui/pages/inventory.rs::populate", 127),
    ("ui/pages/inventory.rs::update_rows", 114),
    ("ui/pages/live.rs::build", 191),
    ("ui/pages/live.rs::rebuild_audio_cards", 136),
    ("ui/pages/live.rs::rebuild_scene_cards", 147),
    ("ui/pages/mixer.rs::populate", 202),
    ("ui/pages/settings.rs::build_appearance_group", 95),
    ("ui/pages/settings.rs::build_custom_css_rows", 90),
    ("ui/pages/settings.rs::build_hotkey_group", 136),
    ("ui/pages/settings/connections.rs::build", 164),
    ("ui/pages/stats.rs::build_activity", 121),
    ("ui/pages/stats.rs::build_gauges", 98),
    ("ui/pages/stats.rs::open_popout", 85),
    ("ui/preflight.rs::show", 298),
    ("ui/preflight/editor.rs::show", 361),
    ("ui/presenters/diagnostics.rs::format_finding", 83),
    ("ui/previews.rs::tick", 87),
    ("ui/quick_actions.rs::build", 160),
    ("ui/quick_actions.rs::card", 160),
    ("ui/quick_actions.rs::picker", 85),
    ("ui/report_history.rs::save", 103),
    ("ui/report_history.rs::show", 172),
    ("ui/session_reports.rs::event_text", 85),
    ("ui/session_reports.rs::show", 174),
    ("ui/sidebar.rs::build", 111),
    ("ui/widgets/audio_card.rs::build", 112),
    ("ui/widgets/audio_card.rs::build_volume_controls", 82),
    ("ui/widgets/deck_controls.rs::build", 82),
    ("ui/widgets/operating_panel.rs::build", 176),
    ("ui/widgets/operating_panel.rs::build_source_detail", 246),
    ("ui/widgets/operating_panel.rs::populate", 416),
    ("ui/widgets/operating_panel.rs::update_detail_values", 90),
    ("ui/widgets/operating_panel.rs::update_status", 104),
    ("ui/widgets/operating_panel/advanced_audio.rs::build", 171),
    ("ui/widgets/output_results_tray.rs::populate", 86),
    ("ui/widgets/scene_card.rs::build", 149),
    ("ui/widgets/status_bar.rs::build", 112),
    ("ui/widgets/studio_controls.rs::transition_row", 119),
    ("ui/widgets/transport_bar.rs::build", 165),
    ("ui/widgets/transport_bar.rs::update", 149),
    ("ui/window.rs::add_pages", 128),
    ("ui/window.rs::apply_event", 558),
    ("ui/window.rs::build_main_window", 211),
];

/// Production functions stay short enough to hold in one's head.
///
/// The file budget alone lets one function fill a whole file. A function
/// spans its signature to its closing brace; attributes, doc comments and
/// test-only functions do not count.
#[test]
fn production_functions_stay_within_budget() {
    let offenders = function_budget(OVERSIZED_FUNCTIONS, FUNCTION_LINE_CAP);

    assert!(
        offenders.is_empty(),
        "Extract a function instead of raising its ceiling, and lower a \
         ceiling to the count it reports. Unlisted functions are capped at \
         {FUNCTION_LINE_CAP} lines:\n{}",
        offenders.join("\n")
    );
}

/// A new or unlisted test file may hold at most this many lines.
const TEST_FILE_LINE_CAP: usize = 600;

/// Test files already over the cap. Each split by topic lowers its entry
/// or removes it.
const TEST_FILE_LINES: &[(&str, usize)] = &[
    ("app/tests.rs", 1127),
    ("controller/app_controller/tests/outputs.rs", 606),
    ("controller/refresh_controller/event_loop_tests.rs", 761),
    ("controller/state/mixer/tests.rs", 1141),
    ("controller/state/tests/event_sequence.rs", 664),
    ("controller/state/tests/outputs.rs", 679),
    ("obs/testing/stateful.rs", 632),
    ("storage/config/tests.rs", 640),
    ("ui/pages/inventory/tests.rs", 1471),
    ("ui/theme/tests.rs", 941),
    ("ui/widgets/operating_panel/tests.rs", 1279),
];

/// Test files stay small enough to find a test in.
///
/// Every line of a file only tests compile counts, from `x/tests.rs` to
/// the fixtures it declares. A suite past the cap splits by topic into
/// `x/tests/<topic>.rs`.
#[test]
fn test_files_stay_within_budget() {
    let budget = Budget {
        cap: TEST_FILE_LINE_CAP,
        unit: "lines",
        measure: line_count,
    };
    let offenders = size_budget(&test_source_files(), TEST_FILE_LINES, &budget);

    assert!(
        offenders.is_empty(),
        "Split the suite by topic instead of raising its ceiling, and lower \
         a ceiling to the count it reports. Unlisted test files are capped \
         at {TEST_FILE_LINE_CAP} lines:\n{}",
        offenders.join("\n")
    );
}

/// A production file may hold at most this many lines of inline test
/// modules.
const INLINE_TEST_MODULE_LINE_CAP: usize = 200;

/// Production files whose inline test modules are already over the cap.
/// Moving a suite to `x/tests.rs` removes its row.
const INLINE_TEST_MODULE_LINES: &[(&str, usize)] = &[
    ("controller/output_controller.rs", 275),
    ("controller/session_controller.rs", 510),
    ("controller/state/bookmarks.rs", 235),
    ("controller/thumbnails.rs", 362),
    ("controller/workspace.rs", 392),
    ("domain/diagnostics/doctor.rs", 475),
    ("domain/diagnostics/health/audio_alerts.rs", 318),
    ("domain/diagnostics/health/stats_alerts.rs", 284),
    ("obs/mapper.rs", 374),
    ("services/audio_debounce.rs", 209),
    ("services/hotkey_service.rs", 261),
    ("services/meter_service.rs", 231),
    ("storage/show_workspaces.rs", 326),
    ("ui/bookmarks.rs", 277),
    ("ui/event_reconciliation.rs", 428),
    ("ui/pages/settings/connections.rs", 444),
    ("ui/presenters/diagnostics.rs", 377),
    ("ui/quick_actions.rs", 327),
    ("ui/session_reports.rs", 217),
    ("ui/widgets/operating_panel/media_progress.rs", 254),
];

/// A few short tests stay inline; a longer suite moves out.
///
/// Inline `#[cfg(test)] mod tests { .. }` lines do not count against the
/// production budget, so without this cap a file can read twice its
/// shipped size. Past the cap the suite moves to `x/tests.rs`.
#[test]
fn inline_test_modules_stay_short() {
    let budget = Budget {
        cap: INLINE_TEST_MODULE_LINE_CAP,
        unit: "lines of inline test modules",
        measure: inline_test_module_lines,
    };
    let offenders = size_budget(&source_files(), INLINE_TEST_MODULE_LINES, &budget);

    assert!(
        offenders.is_empty(),
        "Move the suite to `<module>/tests.rs` instead of raising its \
         ceiling, and lower a ceiling to the count it reports. Unlisted \
         files may hold {INLINE_TEST_MODULE_LINE_CAP} lines of inline test \
         modules:\n{}",
        offenders.join("\n")
    );
}

/// The test-size budgets measure what they say, and an unlisted test file
/// over the cap fails, as a new 700-line suite would.
#[test]
fn test_size_budgets_reject_an_unlisted_file_over_the_cap() {
    let source = "fn shipped() {}
#[cfg(test)]
mod tests {
    fn a() {}
}
mod nested {
    #[cfg(test)]
    mod tests {}
}
#[cfg(test)]
mod suite;";
    assert_eq!(inline_test_module_lines(source), 6);
    assert_eq!(line_count(source), 11);

    let file = PathBuf::from("architecture_tests/scanner_tests.rs");
    assert!(test_source_files().contains(&file));
    let lines = line_count(&std::fs::read_to_string(src_root().join(&file)).unwrap());
    let budget = |cap| Budget {
        cap,
        unit: "lines",
        measure: line_count,
    };
    let files = [file];
    assert!(size_budget(&files, &[], &budget(lines)).is_empty());
    let over_cap = size_budget(&files, &[], &budget(lines - 1));
    let expected = format!("{lines} lines, ceiling {}", lines - 1);
    assert!(
        over_cap.iter().any(|hit| hit.contains(&expected)),
        "{over_cap:?}"
    );
}

/// The `AppState` borrow patterns counted under `src/ui/`, in the column
/// order of [`APP_STATE_BORROWS`]. A zero column means none are left.
const APP_STATE_BORROW_PATTERNS: [&str; 3] =
    [".state.borrow_mut()", ".state.borrow()", "nav.state"];

const APP_STATE_BORROWS: &[(&str, [usize; 3])] = &[
    ("ui/action_shortcuts.rs", [0, 4, 4]),
    ("ui/audio_presets.rs", [1, 13, 14]),
    ("ui/bookmarks.rs", [13, 12, 26]),
    ("ui/command_palette.rs", [4, 6, 10]),
    ("ui/global_shortcuts.rs", [0, 4, 4]),
    ("ui/health_alerts.rs", [7, 5, 12]),
    ("ui/health_alerts/audio_editor.rs", [0, 5, 5]),
    ("ui/hotkeys.rs", [0, 5, 5]),
    ("ui/navigation.rs", [2, 6, 0]),
    ("ui/operator_picker.rs", [15, 18, 33]),
    ("ui/pages/doctor.rs", [9, 6, 15]),
    ("ui/pages/graph.rs", [9, 3, 12]),
    ("ui/pages/inventory.rs", [0, 16, 16]),
    ("ui/pages/live.rs", [0, 6, 6]),
    ("ui/pages/mixer.rs", [5, 7, 12]),
    ("ui/pages/mixer/scene_row.rs", [1, 0, 1]),
    ("ui/pages/settings.rs", [3, 7, 13]),
    ("ui/pages/settings/connections.rs", [1, 13, 14]),
    ("ui/pages/stats.rs", [0, 10, 10]),
    ("ui/persist.rs", [4, 3, 7]),
    ("ui/persist/config.rs", [2, 0, 2]),
    ("ui/persist/registry_scope.rs", [3, 3, 6]),
    ("ui/preflight.rs", [0, 8, 8]),
    ("ui/preflight/editor.rs", [0, 7, 7]),
    ("ui/previews.rs", [0, 5, 5]),
    ("ui/quick_actions.rs", [13, 25, 38]),
    ("ui/report_history.rs", [2, 6, 11]),
    ("ui/session_reports.rs", [3, 1, 4]),
    ("ui/sidebar.rs", [0, 1, 1]),
    ("ui/widgets/audio_card.rs", [1, 3, 4]),
    ("ui/widgets/deck_controls.rs", [1, 12, 13]),
    ("ui/widgets/operating_panel.rs", [1, 11, 11]),
    ("ui/widgets/operating_panel/advanced_audio.rs", [0, 1, 1]),
    ("ui/widgets/operating_panel/media_progress.rs", [6, 2, 8]),
    ("ui/widgets/output_results_tray.rs", [0, 2, 2]),
    ("ui/widgets/scene_card.rs", [0, 3, 3]),
    ("ui/widgets/studio_controls.rs", [2, 6, 6]),
    ("ui/widgets/transport_bar.rs", [0, 4, 4]),
    ("ui/widgets/volume_meter.rs", [0, 1, 1]),
    ("ui/window.rs", [39, 20, 59]),
    ("ui/workspace.rs", [6, 1, 7]),
];

/// Pages and widgets stop reaching into `AppState` directly.
///
/// Every raw borrow is a chance to hold the `RefCell` across a dispatch or
/// a refresher and panic at runtime. `NavigationContext::read` and
/// `update` own that discipline; these counts only fall as callers move
/// to them.
#[test]
fn app_state_borrows_ratchet() {
    let mut offenders = emptied_rows(APP_STATE_BORROWS);
    offenders.extend(
        APP_STATE_BORROW_PATTERNS
            .iter()
            .enumerate()
            .flat_map(|(index, pattern)| ratchet("ui", pattern, &column(APP_STATE_BORROWS, index))),
    );

    assert!(
        offenders.is_empty(),
        "Use `NavigationContext::read` or `update` instead of borrowing \
         `AppState` directly, and lower a ceiling to the count it reports \
         (0 when it says remove it):\n{}",
        offenders.join("\n")
    );
}

const UI_THREAD_LOCALS: &[(&str, usize)] = &[
    ("ui/background_io.rs", 2),
    ("ui/bookmarks.rs", 1),
    ("ui/persist.rs", 2),
    ("ui/report_history.rs", 1),
    ("ui/session_reports.rs", 1),
    ("ui/theme.rs", 1),
    ("ui/widgets/scene_card.rs", 1),
];

/// UI state lives in owned objects, not in hidden thread-local globals.
///
/// A `thread_local!` is state no constructor shows and no test can reset
/// without knowing it exists.
#[test]
fn thread_local_ratchet() {
    let offenders = ratchet("ui", "thread_local!", UI_THREAD_LOCALS);

    assert!(
        offenders.is_empty(),
        "Pass the state in through its owner instead of adding a \
         `thread_local!`, and lower a ceiling to the count it reports:\n{}",
        offenders.join("\n")
    );
}

/// Rows of a per-file table whose every count is zero: nothing is left to
/// hold, so the row goes.
fn emptied_rows<const N: usize>(table: &[(&str, [usize; N])]) -> Vec<String> {
    table
        .iter()
        .filter(|(_, counts)| counts.iter().all(|count| *count == 0))
        .map(|(file, _)| format!("  {file}: nothing left, remove its row"))
        .collect()
}

/// One column of a per-file table as ceilings, leaving out the files at
/// zero in that column.
fn column<const N: usize>(
    table: &[(&'static str, [usize; N])],
    index: usize,
) -> Vec<(&'static str, usize)> {
    table
        .iter()
        .map(|(file, counts)| (*file, counts[index]))
        .filter(|(_, ceiling)| *ceiling > 0)
        .collect()
}

/// The production panic sites counted per file, in the column order of
/// [`PANIC_SITES`]. Methods are matched by name, whatever the receiver.
const PANIC_SITE_KINDS: [(&str, &[Forbidden]); 2] = [
    (
        "`unwrap`/`expect`",
        &[
            Forbidden::MethodCall("unwrap"),
            Forbidden::MethodCall("expect"),
        ],
    ),
    ("raw `lock()`", &[Forbidden::MethodCall("lock")]),
];

/// Production lines per file that call `unwrap`/`expect`, and that call
/// `lock()` directly. `infra/sync.rs` keeps its one `lock()`: it is
/// `lock_or_recover`. `controller/lifecycle.rs` panics on purpose on a
/// poisoned evidence journal or terminal queue and on ID overflow, as its
/// module documentation explains.
const PANIC_SITES: &[(&str, [usize; 2])] = &[
    ("app.rs", [1, 0]),
    ("controller/lifecycle.rs", [7, 5]),
    ("controller/output_controller.rs", [1, 0]),
    ("controller/refresh_controller.rs", [1, 0]),
    ("controller/state/session_reports.rs", [6, 0]),
    ("infra/sync.rs", [0, 1]),
    ("obs/operator_inputs.rs", [1, 0]),
    ("obs/requests.rs", [2, 2]),
    ("obs/sources.rs", [1, 0]),
    ("ui/background_io.rs", [2, 0]),
    ("ui/global_shortcuts.rs", [3, 0]),
    ("ui/mod.rs", [1, 0]),
    ("ui/operator_picker.rs", [2, 0]),
    ("ui/pages/inventory.rs", [15, 0]),
    ("ui/pages/live.rs", [1, 0]),
    ("ui/persist/registry_scope.rs", [1, 0]),
    ("ui/preflight.rs", [1, 0]),
    ("ui/quick_actions.rs", [1, 0]),
    ("ui/widgets/deck_controls.rs", [1, 0]),
    ("ui/widgets/operating_panel.rs", [1, 0]),
    ("ui/window.rs", [1, 0]),
];

/// Production code stops gaining ways to panic.
///
/// An `unwrap` or `expect` turns a missing value into a crash of the whole
/// application, and a raw `lock()` on a std mutex has to choose what a
/// poisoned lock means at every call. `infra::sync::lock_or_recover` makes
/// that choice once. Test-only items never count, and a file without a row
/// may hold none.
#[test]
fn panic_sites_ratchet() {
    let mut offenders = emptied_rows(PANIC_SITES);
    offenders.extend(
        PANIC_SITE_KINDS
            .iter()
            .enumerate()
            .flat_map(|(index, (kind, calls))| {
                violation_ratchet("", calls, &column(PANIC_SITES, index))
                    .into_iter()
                    .map(move |offence| format!("{offence} ({kind})"))
            }),
    );

    assert!(
        offenders.is_empty(),
        "Return the error, or lock a std mutex with \
         `infra::sync::lock_or_recover`, instead of adding an `unwrap`, an \
         `expect` or a raw `lock()`; lower a ceiling to the count it reports \
         (0 when it says remove it):\n{}",
        offenders.join("\n")
    );
}

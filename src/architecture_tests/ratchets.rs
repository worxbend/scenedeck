//! Ratchets: counts that may fall but never rise.
//!
//! Each ceiling equals today's count, exactly. A change that lowers a
//! count lowers its ceiling in the same commit, or the ratchet fails; a
//! ceiling never goes up. A file missing from a table may not gain a match,
//! and a row whose file is gone, renamed or emptied fails until it goes.

use super::scanner::{line_budget, ratchet, violation_ratchet, Forbidden};

/// A new or unlisted file may hold at most this many production lines.
const PRODUCTION_LINE_CAP: usize = 800;

/// Files already over the cap. Each split lowers its entry or removes it.
const OVERSIZED_FILES: &[(&str, usize)] = &[
    ("controller/state.rs", 1079),
    ("obs/client.rs", 865),
    ("ui/pages/inventory.rs", 1505),
    ("ui/pages/live.rs", 861),
    ("ui/pages/mixer.rs", 1216),
    ("ui/pages/settings.rs", 821),
    ("ui/pages/stats.rs", 842),
    ("ui/widgets/audio_card.rs", 883),
    ("ui/widgets/operating_panel.rs", 1464),
    ("ui/window.rs", 1518),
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
    ("ui/pages/mixer.rs", [6, 7, 13]),
    ("ui/pages/settings.rs", [3, 9, 15]),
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
    ("ui/window.rs", [39, 21, 60]),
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

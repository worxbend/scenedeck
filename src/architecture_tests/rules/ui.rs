//! How the UI builds its widgets and reaches the controller.

use crate::architecture_tests::scanner::{source_violations, violations, Forbidden};

/// Pages and widgets reach the controller only through `NavigationContext`.
///
/// `NavigationContext` keeps the controller private: pages send commands
/// through `dispatch`, which drops a command whose session or collection is
/// gone. Keeping the controller behind that handle is what stops pages from
/// growing their own opinions about connection lifecycles or OBS calls.
///
/// `window.rs` and `navigation.rs` are exempt because they are where the
/// application is assembled: one builds the controller, the other wraps it.
#[test]
fn pages_reach_the_controller_only_through_navigation() {
    let offenders = violations(
        "ui",
        &[Forbidden::AnySegment("AppController")],
        &["ui/window.rs", "ui/navigation.rs"],
    );

    assert!(
        offenders.is_empty(),
        "UI pages and widgets must go through `NavigationContext` \
         (`switch_to_page` / `dispatch`) rather than naming \
         `AppController` directly:\n{}",
        offenders.join("\n")
    );
}

const INVENTORY_LIST_BAN: &[Forbidden] = &[
    Forbidden::AnySegment("ColumnView"),
    Forbidden::PathPrefix("build_column_controls"),
];

/// Inventory rows stay a reflowing list.
///
/// `include_str!("inventory.rs")` named one file, so a move to
/// `inventory/mod.rs` compiled against the wrong text or failed outright.
/// `Path::starts_with` matches whole components, so `inventory.rs` and
/// `inventory/` need both scopes. `AnySegment` sees `ColumnView` in a
/// qualified path. Method and field names are not paths;
/// `assert_native_list` checks the built widget for those.
#[test]
fn inventory_does_not_use_a_column_view() {
    let mut offenders = violations("ui/pages/inventory", INVENTORY_LIST_BAN, &[]);
    offenders.extend(violations("ui/pages/inventory.rs", INVENTORY_LIST_BAN, &[]));
    assert!(
        offenders.is_empty(),
        "Inventory must reflow list rows, not a column view:\n{}",
        offenders.join("\n")
    );
}

#[test]
fn column_view_matches_any_segment_and_a_called_name() {
    for source in [
        "fn build() { let _view = ColumnView::new(); }",
        "fn build() { let _view = gtk4::ColumnView::new(); }",
        "fn build() { let _view = foo::ColumnView::new(); }",
        "use gtk4::ColumnView;",
        "fn build() { build_column_controls(); }",
    ] {
        assert!(
            !source_violations(source, INVENTORY_LIST_BAN).is_empty(),
            "scanner missed {source}"
        );
    }
}

const TOAST: &[Forbidden] = &[Forbidden::AnySegment("Toast")];
const STATUS_PAGE: &[Forbidden] = &[Forbidden::AnySegment("StatusPage")];

/// The libadwaita widgets whose title or subtitle parses Pango markup unless
/// a helper turns it off or escapes it: every `AdwPreferencesRow` and
/// `AdwPreferencesGroup`.
const MARKUP_WIDGETS: [&str; 10] = [
    "PreferencesGroup",
    "PreferencesRow",
    "ActionRow",
    "ButtonRow",
    "ComboRow",
    "EntryRow",
    "ExpanderRow",
    "PasswordEntryRow",
    "SpinRow",
    "SwitchRow",
];

const MARKUP_WIDGET_CONSTRUCTORS: [&str; 4] = ["builder", "default", "new", "with_range"];

/// Every constructor path of [`MARKUP_WIDGETS`], however it is qualified.
///
/// The ban names constructors, not types: the scanner visits every path,
/// so banning the type name would also flag imports, fields and arguments.
fn markup_widget_constructors() -> Vec<String> {
    MARKUP_WIDGETS
        .iter()
        .flat_map(|widget| {
            MARKUP_WIDGET_CONSTRUCTORS.map(|constructor| format!("{widget}::{constructor}"))
        })
        .collect()
}

fn path_suffixes(paths: &[String]) -> Vec<Forbidden<'_>> {
    paths
        .iter()
        .map(|path| Forbidden::PathSuffix(path))
        .collect()
}

/// Widgets that parse Pango markup show OBS and network text as typed.
///
/// `AdwToast:title`, `AdwStatusPage:description`, `AdwPreferencesGroup`
/// titles and `AdwPreferencesRow` titles and subtitles parse Pango markup,
/// and all of them can carry a scene name or an error message. A scene
/// named `Q&A` blanked the Mixer error page and a scene-path group title,
/// and could spoof toast text. The literal helpers are the only places that
/// build these widgets: `ui::markup` for toasts, rows and groups,
/// `ui::widgets::status_page` for status pages.
///
/// The scan matches constructor paths, so it does not see a widget built
/// through `glib::Object::builder::<T>()`, nor a group title or description
/// set after construction. A later description goes through
/// `ui::markup::set_literal_description`.
#[test]
fn markup_parsing_widgets_go_through_the_literal_helpers() {
    let constructors = markup_widget_constructors();
    let mut offenders = violations("", TOAST, &["ui/markup.rs"]);
    offenders.extend(violations("", STATUS_PAGE, &["ui/widgets/status_page.rs"]));
    offenders.extend(violations(
        "",
        &path_suffixes(&constructors),
        &["ui/markup.rs"],
    ));

    assert!(
        offenders.is_empty(),
        "Build toasts with `ui::markup::plain_toast`, preferences rows with \
         the `ui::markup::plain_*_row` builders, preferences groups with \
         `ui::markup::literal_group` and its siblings, and status pages with \
         `ui::widgets::status_page::status_page`:\n{}",
        offenders.join("\n")
    );
}

#[test]
fn markup_widget_ban_matches_constructors_but_not_type_names() {
    let constructors = markup_widget_constructors();
    let ban = path_suffixes(&constructors);
    for source in [
        "fn build() { let _row = adw::ActionRow::builder().build(); }",
        "fn build() { let _row = ComboRow::builder().build(); }",
        "fn build() { let _row = adw::SpinRow::with_range(0.0, 1.0, 1.0); }",
        "fn build() { let _row = ExpanderRow::new(); }",
        "fn build() { let _group = adw::PreferencesGroup::default(); }",
        "fn build() { let _group = PreferencesGroup::new(); }",
    ] {
        assert!(
            !source_violations(source, &ban).is_empty(),
            "scanner missed {source}"
        );
    }
    for source in [
        "use adw::{prelude::*, ActionRow, PreferencesGroup};",
        "fn fill(row: &adw::ActionRow, group: &PreferencesGroup) {}",
        "struct Rows { combo: adw::ComboRow, entry: Option<adw::EntryRow> }",
        "fn build() -> adw::builders::ActionRowBuilder { todo!() }",
    ] {
        assert!(
            source_violations(source, &ban).is_empty(),
            "scanner flagged a type name in {source}"
        );
    }
}

#[test]
fn literal_helper_ban_matches_qualified_and_imported_names() {
    for source in [
        "fn build() { let _toast = adw::Toast::new(\"x\"); }",
        "fn build() { let _toast = Toast::builder().build(); }",
        "use adw::{prelude::*, Toast};",
    ] {
        assert!(
            !source_violations(source, TOAST).is_empty(),
            "scanner missed {source}"
        );
    }
    for source in [
        "fn build() { let _page = StatusPage::builder().build(); }",
        "use adw::{prelude::*, StatusPage};",
    ] {
        assert!(
            !source_violations(source, STATUS_PAGE).is_empty(),
            "scanner missed {source}"
        );
    }
}

//! How the UI builds its widgets and reaches the controller.

use crate::architecture_tests::scanner::{source_violations, violations, Forbidden};

/// Pages and widgets reach the controller only through `NavigationContext`.
///
/// `NavigationContext` exposes exactly two things: switch to a page, and
/// dispatch a command. That narrow surface is what keeps the pages from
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

/// Toasts and status pages show OBS and network text as typed.
///
/// `AdwToast:title` and `AdwStatusPage:description` parse Pango markup, and
/// both often carry a scene name or an error message. A scene named `Q&A`
/// blanked the Mixer error page and could spoof toast text. The two helpers
/// are the only places that build either widget.
#[test]
fn toasts_and_status_pages_go_through_the_literal_helpers() {
    let mut offenders = violations("", TOAST, &["ui/markup.rs"]);
    offenders.extend(violations("", STATUS_PAGE, &["ui/widgets/status_page.rs"]));

    assert!(
        offenders.is_empty(),
        "Build toasts with `ui::markup::plain_toast` and status pages with \
         `ui::widgets::status_page::status_page`:\n{}",
        offenders.join("\n")
    );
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

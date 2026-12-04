use std::{cell::RefCell, rc::Rc, sync::Arc};

use crate::controller::test_support::deps::NoPassword;

#[test]
#[ignore = "requires a disposable GTK display; no keyring or OBS access"]
fn native_settings_constructor_releases_entries_and_hotkey_rows() {
    crate::ui::native_test!(|| {
        use adw::prelude::*;
        let (nav, _stack, _runtime, _events) = crate::ui::test_support::navigation();
        let (page, refresh) = super::build(&nav, Arc::new(NoPassword));
        fn rows(widget: &gtk4::Widget, tracked: &mut Vec<glib::WeakRef<gtk4::Widget>>) {
            if widget.is::<adw::EntryRow>()
                || widget.is::<adw::ComboRow>()
                || widget.is::<adw::SpinRow>()
            {
                tracked.push(widget.downgrade());
            }
            let mut child = widget.first_child();
            while let Some(widget) = child {
                child = widget.next_sibling();
                rows(&widget, tracked);
            }
        }
        let mut tracked = Vec::new();
        rows(&page, &mut tracked);
        assert!(
            tracked.len() >= 10,
            "track real host/port and hotkey descendants"
        );
        let weak = page.downgrade();
        drop(page);
        refresh(); // A retained public refresher must not own descendants.
        assert!(weak.upgrade().is_none(), "Settings root retained");
        assert!(
            tracked.iter().all(|row| row.upgrade().is_none()),
            "Settings entries/hotkey rows retained"
        );
    });
}

#[test]
#[ignore = "requires a native GTK display; no keyring or OBS access"]
fn native_settings_rows_render_external_status_and_notice_literally() {
    let isolated = crate::infra::isolated_test!();
    if !isolated.is_child() {
        isolated.run_child();
        return;
    }
    use crate::controller::{app_controller::AppController, state::AppState};
    use crate::domain::connection::status::ObsStatus;
    use adw::prelude::*;
    crate::ui::test_support::require_native_runner();
    adw::init().expect("native GTK display");
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    let (tx, _events) = std::sync::mpsc::sync_channel(8);
    let payload = "<a href=\"https://example.invalid\">OBS & path <b>literal</b></a>";
    let state = Rc::new(RefCell::new(AppState::new(
        crate::storage::config::AppConfig::default(),
        crate::storage::registry::SceneRegistry::default(),
        vec![payload.into()],
    )));
    state.borrow_mut().obs_status = ObsStatus::Error(payload.into());
    let nav = crate::ui::navigation::NavigationContext::new(
        state,
        gtk4::Stack::new(),
        Rc::new(RefCell::new(AppController::new(
            runtime.handle().clone(),
            tx,
        ))),
    );
    let (page, _) = super::build(&nav, Arc::new(NoPassword));
    fn visit(widget: &gtk4::Widget, payload: &str, literal_count: &mut usize) {
        if let Some(row) = widget.downcast_ref::<adw::PreferencesRow>() {
            assert!(
                !row.uses_markup(),
                "settings row must be literal: {} ({})",
                row.title(),
                widget.type_().name()
            );
        }
        if let Some(label) = widget.downcast_ref::<gtk4::Label>() {
            if label.text().contains(payload) {
                assert!(!label.uses_markup());
                *literal_count += 1;
            }
        }
        let mut child = widget.first_child();
        while let Some(widget) = child {
            visit(&widget, payload, literal_count);
            child = widget.next_sibling();
        }
    }
    let mut literal_count = 0;
    visit(&page, payload, &mut literal_count);
    assert!(
        literal_count >= 2,
        "notice and external status must retain the exact payload"
    );
}

/// One entry per preferences group and per control in it, in page order: the
/// widget type, then the title (a loose button gives its label).
fn page_outline(widget: &gtk4::Widget, outline: &mut Vec<(String, String)>) {
    use adw::prelude::*;
    if let Some(group) = widget.downcast_ref::<adw::PreferencesGroup>() {
        outline.push(("group".into(), group.title().into()));
    } else if let Some(row) = widget.downcast_ref::<adw::PreferencesRow>() {
        // A row's children are its own parts, not further controls.
        outline.push((widget.type_().name().into(), row.title().into()));
        return;
    } else if let Some(button) = widget.downcast_ref::<gtk4::Button>() {
        outline.push((widget.type_().name().into(), button_text(button)));
        return;
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        page_outline(&current, outline);
        child = current.next_sibling();
    }
}

/// A button's label, whether it is the label property or a child label.
fn button_text(button: &gtk4::Button) -> String {
    use adw::prelude::*;
    if let Some(label) = button.label() {
        return label.into();
    }
    crate::ui::test_support::find_where(button.upcast_ref(), |widget| widget.is::<gtk4::Label>())
        .and_downcast::<gtk4::Label>()
        .map(|label| label.text().into())
        .unwrap_or_default()
}

#[test]
#[ignore = "requires a disposable GTK display; no keyring or OBS access"]
fn native_settings_page_keeps_every_group_and_row_in_order() {
    crate::ui::native_test!(|| {
        use crate::fl;
        use crate::infra::i18n::LANGUAGE_LOADER;
        let (nav, _stack, _runtime, _events) = crate::ui::test_support::navigation();
        let (page, _) = super::build(&nav, Arc::new(NoPassword));
        let mut outline = Vec::new();
        page_outline(&page, &mut outline);

        let group = "group";
        let combo = "AdwComboRow";
        let switch = "AdwSwitchRow";
        let entry = "AdwEntryRow";
        let action = "AdwActionRow";
        let expected: Vec<(&str, String)> = vec![
            (group, fl!(LANGUAGE_LOADER, "settings-appearance-title")),
            (combo, fl!(LANGUAGE_LOADER, "settings-color-scheme-title")),
            (combo, fl!(LANGUAGE_LOADER, "settings-motion-title")),
            (combo, fl!(LANGUAGE_LOADER, "settings-theme-title")),
            (switch, fl!(LANGUAGE_LOADER, "settings-custom-css-title")),
            (
                entry,
                fl!(LANGUAGE_LOADER, "settings-custom-light-css-title"),
            ),
            (
                entry,
                fl!(LANGUAGE_LOADER, "settings-custom-dark-css-title"),
            ),
            (action, fl!(LANGUAGE_LOADER, "settings-reload-css-title")),
            (action, fl!(LANGUAGE_LOADER, "settings-theme-status-title")),
            (switch, fl!(LANGUAGE_LOADER, "settings-scene-previews")),
            (group, fl!(LANGUAGE_LOADER, "settings-language-title")),
            (
                combo,
                fl!(LANGUAGE_LOADER, "settings-display-language-title"),
            ),
            (
                action,
                fl!(LANGUAGE_LOADER, "settings-language-status-title"),
            ),
            (group, fl!(LANGUAGE_LOADER, "settings-obs-connection-title")),
            (combo, fl!(LANGUAGE_LOADER, "settings-connections-picker")),
            (entry, fl!(LANGUAGE_LOADER, "settings-connection-name")),
            (entry, fl!(LANGUAGE_LOADER, "settings-host-title")),
            (entry, fl!(LANGUAGE_LOADER, "settings-port-title")),
            (
                action,
                fl!(LANGUAGE_LOADER, "settings-connection-unencrypted-remote"),
            ),
            (
                "AdwPasswordEntryRow",
                fl!(LANGUAGE_LOADER, "settings-password-title"),
            ),
            (action, fl!(LANGUAGE_LOADER, "settings-password-title")),
            (action, fl!(LANGUAGE_LOADER, "settings-connection-add")),
            (action, fl!(LANGUAGE_LOADER, "settings-connection-connect")),
            (group, fl!(LANGUAGE_LOADER, "settings-output-safety-title")),
            (
                switch,
                fl!(LANGUAGE_LOADER, "settings-confirm-start-stream-title"),
            ),
            (
                switch,
                fl!(LANGUAGE_LOADER, "settings-confirm-stop-stream-title"),
            ),
            (
                switch,
                fl!(LANGUAGE_LOADER, "settings-confirm-start-recording-title"),
            ),
            (
                switch,
                fl!(LANGUAGE_LOADER, "settings-confirm-stop-recording-title"),
            ),
            (group, fl!(LANGUAGE_LOADER, "settings-hotkeys-title")),
            (
                switch,
                fl!(LANGUAGE_LOADER, "settings-hotkeys-enabled-title"),
            ),
            (combo, fl!(LANGUAGE_LOADER, "settings-hotkeys-style-title")),
            (combo, fl!(LANGUAGE_LOADER, "settings-hotkeys-leader-title")),
            (
                "AdwSpinRow",
                fl!(LANGUAGE_LOADER, "settings-hotkeys-timeout-title"),
            ),
            (
                action,
                fl!(LANGUAGE_LOADER, "settings-hotkeys-preview-title"),
            ),
            (group, fl!(LANGUAGE_LOADER, "binding-title")),
            ("GtkButton", fl!(LANGUAGE_LOADER, "binding-manage")),
            (group, fl!(LANGUAGE_LOADER, "history-title")),
            ("GtkButton", fl!(LANGUAGE_LOADER, "history-title")),
            (group, String::new()),
            (action, fl!(LANGUAGE_LOADER, "settings-obs-status-title")),
        ];
        let expected: Vec<(String, String)> = expected
            .into_iter()
            .map(|(kind, title)| (kind.to_owned(), title))
            .collect();
        assert_eq!(outline, expected);
    });
}

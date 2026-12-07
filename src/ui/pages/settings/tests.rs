use std::{cell::RefCell, rc::Rc, sync::Arc};

use crate::controller::state::AppState;
use crate::controller::test_support::deps::NoPassword;
use crate::domain::connection::status::ObsStatus;
use crate::storage::{config::AppConfig, registry::SceneRegistry};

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
    use crate::controller::app_controller::AppController;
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

fn state_with_status(status: ObsStatus) -> AppState {
    let mut state = AppState::new(AppConfig::default(), SceneRegistry::default(), Vec::new());
    state.obs_status = status;
    state
}

fn connected(obs_version: &str) -> ObsStatus {
    ObsStatus::Connected {
        obs_version: obs_version.into(),
    }
}

#[test]
fn obs_status_text_names_each_connection_state() {
    let status = |obs_status| super::obs_status_text(&state_with_status(obs_status));

    assert_eq!(status(ObsStatus::Disconnected), "Not connected to OBS.");
    assert_eq!(status(ObsStatus::Connecting), "Connecting to OBS…");
    assert_eq!(status(connected("30.2.0")), "Connected — OBS 30.2.0");
    assert_eq!(
        status(ObsStatus::Error("auth failed".into())),
        "Error: auth failed"
    );
}

#[test]
fn obs_status_text_names_the_saved_connection_and_its_endpoint() {
    use crate::storage::config::{ObsConfig, SavedConnection};

    let mut state = state_with_status(connected("30.2.0"));
    state.config.connections = vec![SavedConnection {
        id: "studio".into(),
        name: "Studio PC".into(),
        obs: ObsConfig::default(),
        security: crate::domain::connection::tls::ConnectionSecurity::default(),
    }];
    state.scope.connect("studio.local:4455".into());
    state.connected_connection_id = Some("studio".into());

    assert_eq!(
        super::obs_status_text(&state),
        "Connected to Studio PC (studio.local:4455), OBS 30.2.0"
    );
}

#[test]
fn obs_status_text_calls_an_unsaved_connection_obs() {
    let mut state = state_with_status(connected("30.2.0"));
    state.scope.connect("event.local:4455".into());
    state.connected_connection_id = Some("forgotten".into());

    assert_eq!(
        super::obs_status_text(&state),
        "Connected to OBS (event.local:4455), OBS 30.2.0"
    );
}

#[test]
fn hotkey_preview_names_the_first_and_last_slot_bindings() {
    use crate::domain::program::hotkey::{LeaderKey, SceneHotkeyConfig, SceneHotkeyStyle};

    let direct = SceneHotkeyConfig::default();
    assert_eq!(
        super::hotkey_preview_text(&direct),
        "Ctrl+1 … Ctrl+0 switch the first 10 scenes on Live."
    );

    let leader = SceneHotkeyConfig {
        style: SceneHotkeyStyle::Leader,
        leader: LeaderKey::Comma,
        ..SceneHotkeyConfig::default()
    };
    assert_eq!(
        super::hotkey_preview_text(&leader),
        "Comma then 1 … Comma then 0 switch the first 10 scenes on Live."
    );
}

#[test]
fn hotkey_preview_says_when_hotkeys_are_off() {
    use crate::domain::program::hotkey::SceneHotkeyConfig;

    let disabled = SceneHotkeyConfig {
        enabled: false,
        ..SceneHotkeyConfig::default()
    };

    assert_eq!(
        super::hotkey_preview_text(&disabled),
        "Scene hotkeys are turned off."
    );
}

#[test]
fn theme_report_text_names_the_loaded_theme_or_lists_its_warnings() {
    use crate::ui::theme::{ThemeApplyReport, ThemeVariant};

    let loaded = ThemeApplyReport {
        theme_id: "nord".into(),
        variant: ThemeVariant::Dark,
        custom_css_path: None,
        warnings: Vec::new(),
    };
    assert_eq!(super::theme_report_text(&loaded), "Loaded nord (Dark).");

    let warned = ThemeApplyReport {
        warnings: vec!["light.css: unreadable".into(), "dark.css: missing".into()],
        ..loaded
    };
    assert_eq!(
        super::theme_report_text(&warned),
        "light.css: unreadable\ndark.css: missing"
    );
}

#[test]
fn path_text_shows_a_set_path_and_leaves_an_unset_one_blank() {
    let path = std::path::PathBuf::from("/home/op/.config/scenedeck/light.css");

    assert_eq!(
        super::path_text(Some(&path)),
        "/home/op/.config/scenedeck/light.css"
    );
    assert_eq!(super::path_text(None), "");
}

#[test]
#[ignore = "requires a disposable GTK display; no keyring or OBS access"]
fn a_failed_settings_save_blocks_close_until_acknowledged() {
    crate::ui::native_test!(|| {
        use adw::prelude::*;
        use std::rc::Rc;
        use std::time::Duration;

        let row = adw::ActionRow::new();
        let error = crate::storage::error::StorageError::denied_config_write("disk full");
        super::report_save_failure(&row, &error);
        assert!(row.subtitle().unwrap_or_default().contains("disk full"));

        let main_loop = glib::MainLoop::new(None, false);
        let outcome = Rc::new(std::cell::Cell::new(None));
        crate::ui::background_io::flush_pending(Duration::from_secs(1), {
            let main_loop = main_loop.clone();
            let outcome = Rc::clone(&outcome);
            move |result| {
                outcome.set(Some(result));
                main_loop.quit();
            }
        });
        main_loop.run();
        assert_eq!(
            outcome.get(),
            Some(Err(crate::ui::background_io::FlushError::WorkerFailed))
        );
    });
}

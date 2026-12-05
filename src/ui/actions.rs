//! Application-wide `gio::Action` registrations.
//!
//! Actions can be triggered by keyboard shortcuts, app-menu items, or D-Bus.
//! Keep command-dispatch logic here rather than inline in signal handlers.

use adw::prelude::*;

use crate::app_info::{APP_ID, APP_NAME, APP_VERSION};
use crate::controller::command::AppCommand;
use crate::controller::state::Page;
use crate::domain::{kernel::keystroke::Modifiers, workspace::action_shortcut::AppShortcut};
use crate::ui::navigation::NavigationContext;

pub(super) fn install(
    app: &adw::Application,
    window: &adw::ApplicationWindow,
    nav: NavigationContext,
) {
    let app = app.clone();
    let window = window.clone();
    let nav = nav.clone();

    register_simple_action(&app, "quit", Some(AppShortcut::QUIT), {
        let app = app.clone();
        move || app.quit()
    });

    register_simple_action(&app, "about", None, {
        let window = window.clone();
        move || show_about(&window)
    });

    register_simple_action(&app, "reconnect", Some(AppShortcut::RECONNECT), {
        let nav = nav.clone();
        move || nav.dispatch(AppCommand::Connect)
    });

    register_simple_action(&app, "settings", Some(AppShortcut::SETTINGS), {
        let nav = nav.clone();
        move || nav.switch_to_page(Page::Settings)
    });

    // The guide is reachable without hunting for the sidebar row.
    register_simple_action(&app, "help", Some(AppShortcut::HELP), {
        let nav = nav.clone();
        move || nav.switch_to_page(Page::Help)
    });

    register_simple_action(
        &app,
        "command-palette",
        Some(AppShortcut::COMMAND_PALETTE),
        {
            let nav = nav.clone();
            let window = window.downgrade();
            move || {
                if let Some(window) = window.upgrade() {
                    super::command_palette::show(&window, &nav);
                }
            }
        },
    );
}

/// Present the About window.
///
/// Both the `app.about` action registered here and the About button in the
/// window header open this, so it lives in one place rather than as two
/// identical builders that could drift apart.
pub(super) fn show_about(parent: &adw::ApplicationWindow) {
    let about = adw::AboutWindow::builder()
        .application_name(APP_NAME)
        .application_icon(APP_ID)
        .version(APP_VERSION)
        .developer_name("worxbend")
        .license_type(gtk4::License::MitX11)
        .transient_for(parent)
        .build();
    about.add_css_class("scenedeck-about-window");
    about.present();
}

fn register_simple_action(
    app: &adw::Application,
    action_name: &'static str,
    shortcut: Option<AppShortcut>,
    handler: impl Fn() + 'static,
) {
    let action = gio::SimpleAction::new(action_name, None);
    action.connect_activate(move |_, _| handler());
    app.add_action(&action);

    if let Some(shortcut) = shortcut {
        let action_name = format!("app.{action_name}");
        app.set_accels_for_action(&action_name, &[accelerator(shortcut).as_str()]);
    }
}

/// The GTK accelerator for `shortcut`. GTK names punctuation keys, so the
/// domain's `,` is `comma` here.
fn accelerator(shortcut: AppShortcut) -> String {
    let Modifiers {
        ctrl,
        alt,
        shift,
        logo,
    } = shortcut.modifiers;
    let held = [
        (ctrl, "<Primary>"),
        (alt, "<Alt>"),
        (shift, "<Shift>"),
        (logo, "<Super>"),
    ];
    let mut accel: String = held
        .into_iter()
        .filter_map(|(held, name)| held.then_some(name))
        .collect();
    accel.push_str(match shortcut.key {
        "," => "comma",
        key => key,
    });
    accel
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::workspace::action_shortcut::RESERVED_APP_SHORTCUTS;

    #[test]
    fn reserved_app_shortcuts_become_the_registered_accelerators() {
        let accelerators: Vec<String> = RESERVED_APP_SHORTCUTS
            .into_iter()
            .map(accelerator)
            .collect();
        assert_eq!(
            accelerators,
            [
                "<Primary>q",
                "<Primary>r",
                "<Primary>comma",
                "F1",
                "<Primary>k"
            ]
        );
    }
}

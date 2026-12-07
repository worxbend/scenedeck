//! Window-level keyboard handling for Live-page scene shortcuts.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::fl;
use adw::prelude::*;
use gtk4::gdk;
use gtk4::gdk::prelude::DisplayExtManual;

use crate::controller::command::AppCommand;
use crate::controller::state::Page;
use crate::domain::kernel::keystroke::{KeyStroke, KeySymbol, Modifiers};
use crate::domain::program::hotkey::resolver::{HotkeyOutcome, SceneHotkeyResolver};
use crate::domain::program::hotkey::SceneHotkeyConfig;
use crate::infra::i18n::LANGUAGE_LOADER;
use crate::presentation::hotkey::hint_label;
use crate::ui::markup::plain_toast;
use crate::ui::navigation::NavigationContext;
use crate::ui::pages::live::LivePageHandle;

/// How long the "no scene in that slot" notice replaces the shortcut caption.
const HOTKEY_MISS_NOTICE: Duration = Duration::from_secs(2);

/// Distinguishes identical notices armed at different times.
#[derive(Default)]
pub(crate) struct NoticeGeneration(Cell<u64>);

impl NoticeGeneration {
    pub(super) fn advance(&self) -> u64 {
        let next = self.0.get().wrapping_add(1);
        self.0.set(next);
        next
    }

    fn current(&self) -> u64 {
        self.0.get()
    }

    fn accepts(&self, token: u64) -> bool {
        self.current() == token
    }
}

/// Wire Live-page scene shortcuts to a window-level key controller.
///
/// The controller runs in the capture phase so bare digits and the leader key
/// are seen before any focused widget consumes them, and it re-reads the
/// current settings on every press so changes apply immediately.
pub(super) fn install(
    window: &adw::ApplicationWindow,
    nav: &NavigationContext,
    live: Rc<LivePageHandle>,
    toast: &adw::ToastOverlay,
) {
    let resolver = Rc::new(RefCell::new(SceneHotkeyResolver::new()));
    let pressed = Rc::new(RefCell::new(std::collections::HashSet::new()));
    let controller = gtk4::EventControllerKey::new();
    controller.set_propagation_phase(gtk4::PropagationPhase::Capture);
    controller.connect_key_pressed({
        let resolver = resolver.clone();
        let pressed = pressed.clone();
        let toast = toast.downgrade();
        let nav = nav.clone();
        let window = window.downgrade();
        let live = Rc::downgrade(&live);
        move |_, keyval, keycode, modifier_state| {
            let (Some(window), Some(live)) = (window.upgrade(), live.upgrade()) else {
                return glib::Propagation::Proceed;
            };
            if text_input_has_focus(&window) {
                resolver.borrow_mut().disarm();
                return glib::Propagation::Proceed;
            }
            // GTK auto-repeat re-emits key-pressed while a key is held: a repeat
            // of a consumed press stays consumed; other repeats reach widgets.
            if pressed.borrow().contains(&keycode) {
                return glib::Propagation::Stop;
            }
            let binding =
                crate::ui::action_shortcuts::chord(&window, keyval, keycode, modifier_state)
                    .and_then(|key| {
                        crate::ui::action_shortcuts::matching(&nav.state.borrow(), &key).cloned()
                    });
            if let Some(binding) = binding {
                resolver.borrow_mut().disarm();
                // The desktop owns confirmed global bindings, including while
                // this window is focused. Never dispatch a second local copy.
                if nav.global_shortcuts.borrow().owns(&binding) {
                    return glib::Propagation::Stop;
                }
                pressed.borrow_mut().insert(keycode);
                if !crate::ui::action_catalog::execute(
                    &nav.scoped().registry_scoped(),
                    &crate::ui::action_catalog::CatalogAction::Operator(binding.action),
                ) {
                    if let Some(toast) = toast.upgrade() {
                        toast.add_toast(plain_toast(&fl!(LANGUAGE_LOADER, "binding-unavailable")));
                    }
                    crate::ui::workspace::refresh(&nav);
                }
                return glib::Propagation::Stop;
            }
            let stroke = KeyStroke::new(
                key_symbol(&window, keyval, keycode),
                modifiers_from_state(modifier_state),
            );
            if apply_scene_stroke(&nav, &live, &resolver, stroke).consumes_event() {
                pressed.borrow_mut().insert(keycode);
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        }
    });
    controller.connect_key_released({
        let pressed = pressed.clone();
        move |_, _, code, _| {
            pressed.borrow_mut().remove(&code);
        }
    });
    window.connect_is_active_notify(move |window| {
        if !window.is_active() {
            pressed.borrow_mut().clear();
            resolver.borrow_mut().disarm();
        }
    });
    window.add_controller(controller);
}

/// Resolve `stroke` as a Live-page scene shortcut and act on the outcome.
///
/// Off the Live page, or with scene hotkeys turned off, the stroke is not a
/// shortcut and any armed leader is dropped.
fn apply_scene_stroke(
    nav: &NavigationContext,
    live: &Rc<LivePageHandle>,
    resolver: &RefCell<SceneHotkeyResolver>,
    stroke: KeyStroke,
) -> HotkeyOutcome {
    let hotkeys = nav.state.borrow().config.hotkeys;
    if nav.state.borrow().current_page != Page::Live || !hotkeys.enabled {
        resolver.borrow_mut().disarm();
        return HotkeyOutcome::Ignored;
    }
    let outcome = resolver
        .borrow_mut()
        .resolve(&hotkeys, stroke, Instant::now());
    apply_outcome(nav, live, &hotkeys, outcome);
    outcome
}

fn apply_outcome(
    nav: &NavigationContext,
    live: &Rc<LivePageHandle>,
    hotkeys: &SceneHotkeyConfig,
    outcome: HotkeyOutcome,
) {
    use crate::ui::pages::live::set_hotkey_hint;

    match outcome {
        HotkeyOutcome::Ignored => {}
        HotkeyOutcome::LeaderArmed => {
            let notice = fl!(LANGUAGE_LOADER, "hotkey-hint-leader-armed");
            set_hotkey_hint(live, Some(&notice));
            expire_notice(live, hotkeys.leader_timeout().duration());
        }
        HotkeyOutcome::LeaderCancelled => {
            set_hotkey_hint(live, None);
        }
        HotkeyOutcome::Activate(slot) => {
            let scene = {
                let state = nav.state.borrow();
                if state.show_registry.status == crate::controller::state::RegistryStatus::Ready {
                    let deck = state.registry.deck_view(&state.scene_inventory);
                    deck.scene_for_slot(slot).cloned()
                } else {
                    None
                }
            };
            match scene {
                Some(scene_id) => {
                    tracing::debug!(slot = slot.index(), scene = %scene_id, "scene hotkey switch");
                    set_hotkey_hint(live, None);
                    nav.dispatch(AppCommand::SwitchPrimaryScene(scene_id));
                }
                None => {
                    let notice = fl!(
                        LANGUAGE_LOADER,
                        "hotkey-hint-empty-slot",
                        slot = slot.number().to_string()
                    );
                    set_hotkey_hint(live, Some(&notice));
                    expire_notice(live, HOTKEY_MISS_NOTICE);
                }
            }
        }
    }
}

fn expire_notice(live: &Rc<LivePageHandle>, timeout: Duration) {
    let token = live.hotkey_notice_generation.current();
    let live = Rc::downgrade(live);
    glib::timeout_add_local_once(timeout, move || {
        if let Some(live) = live.upgrade() {
            if live.hotkey_notice_generation.accepts(token) {
                crate::ui::pages::live::set_hotkey_hint(&live, None);
            }
        }
    });
}

pub(crate) fn scene_hint(nav: &NavigationContext, hotkeys: &SceneHotkeyConfig) -> Option<String> {
    let binding = hint_label(hotkeys)?;
    let studio = nav
        .state
        .borrow()
        .workspace
        .snapshot
        .as_ref()
        .is_some_and(|snapshot| snapshot.studio.mode.is_on());
    Some(if studio {
        fl!(LANGUAGE_LOADER, "hotkey-hint-stage-take", binding = binding)
    } else {
        binding
    })
}

fn text_input_has_focus(window: &adw::ApplicationWindow) -> bool {
    gtk4::prelude::RootExt::focus(window).is_some_and(|widget| {
        widget.is::<gtk4::Editable>()
            || widget.is::<gtk4::TextView>()
            || widget.is::<gtk4::SearchEntry>()
    })
}

pub(crate) fn modifiers_from_state(state: gdk::ModifierType) -> Modifiers {
    Modifiers {
        ctrl: state.contains(gdk::ModifierType::CONTROL_MASK),
        alt: state.contains(gdk::ModifierType::ALT_MASK),
        shift: state.contains(gdk::ModifierType::SHIFT_MASK),
        logo: state.contains(gdk::ModifierType::SUPER_MASK),
    }
}

fn key_symbol(window: &adw::ApplicationWindow, keyval: gdk::Key, keycode: u32) -> KeySymbol {
    match keyval {
        gdk::Key::space | gdk::Key::KP_Space => KeySymbol::Space,
        gdk::Key::comma | gdk::Key::KP_Separator => KeySymbol::Comma,
        gdk::Key::semicolon => KeySymbol::Semicolon,
        gdk::Key::backslash => KeySymbol::Backslash,
        gdk::Key::grave | gdk::Key::dead_grave => KeySymbol::Grave,
        gdk::Key::Escape => KeySymbol::Escape,
        gdk::Key::Shift_L
        | gdk::Key::Shift_R
        | gdk::Key::Control_L
        | gdk::Key::Control_R
        | gdk::Key::Alt_L
        | gdk::Key::Alt_R
        | gdk::Key::Meta_L
        | gdk::Key::Meta_R
        | gdk::Key::Super_L
        | gdk::Key::Super_R
        | gdk::Key::Hyper_L
        | gdk::Key::Hyper_R
        | gdk::Key::Caps_Lock
        | gdk::Key::Shift_Lock
        | gdk::Key::Num_Lock
        | gdk::Key::ISO_Level3_Shift => KeySymbol::Modifier,
        _ => match digit_for_keyval(keyval).or_else(|| digit_for_keycode(window, keycode)) {
            Some(digit) => KeySymbol::Digit(digit),
            None => KeySymbol::Other,
        },
    }
}

fn digit_for_keyval(keyval: gdk::Key) -> Option<u8> {
    match keyval {
        gdk::Key::KP_0 => return Some(0),
        gdk::Key::KP_1 => return Some(1),
        gdk::Key::KP_2 => return Some(2),
        gdk::Key::KP_3 => return Some(3),
        gdk::Key::KP_4 => return Some(4),
        gdk::Key::KP_5 => return Some(5),
        gdk::Key::KP_6 => return Some(6),
        gdk::Key::KP_7 => return Some(7),
        gdk::Key::KP_8 => return Some(8),
        gdk::Key::KP_9 => return Some(9),
        _ => {}
    }
    keyval
        .to_unicode()
        .and_then(|character| character.to_digit(10))
        .map(|digit| digit as u8)
}

fn digit_for_keycode(window: &adw::ApplicationWindow, keycode: u32) -> Option<u8> {
    let display = WidgetExt::display(window);
    display
        .map_keycode(keycode)?
        .into_iter()
        .find_map(|(map, keyval)| digit_at_level_zero(map.level(), keyval))
}

/// Scene slots use the unshifted symbol, the same level `captured_chord` keeps.
fn digit_at_level_zero(level: i32, keyval: gdk::Key) -> Option<u8> {
    if level != 0 {
        return None;
    }
    digit_for_keyval(keyval)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::program::hotkey::LeaderTimeout;

    #[test]
    fn scene_digit_uses_only_the_unshifted_symbol() {
        assert_eq!(digit_at_level_zero(0, gdk::Key::_1), Some(1));
        assert_eq!(digit_at_level_zero(1, gdk::Key::_1), None);
    }

    #[test]
    fn identical_rearmed_notices_reject_old_expiry_tokens() {
        let notice = NoticeGeneration::default();
        let first = notice.advance();
        let second = notice.advance();
        assert!(!notice.accepts(first));
        assert!(notice.accepts(second));
        notice.advance();
        assert!(!notice.accepts(second));
    }
    #[test]
    fn adapter_timeout_uses_the_resolvers_effective_window() {
        for (raw, expected) in [
            (0, LeaderTimeout::MIN.as_millis()),
            (1_500, 1_500),
            (u64::MAX, LeaderTimeout::MAX.as_millis()),
        ] {
            let hotkeys = SceneHotkeyConfig {
                leader_timeout_ms: raw,
                ..Default::default()
            };
            assert_eq!(
                hotkeys.leader_timeout().duration(),
                Duration::from_millis(expected)
            );
        }
    }
    /// Slots follow curation order, so they stay empty until it is Ready
    /// rather than binding digits to a guessed order.
    #[test]
    #[ignore = "requires a native GTK display"]
    fn native_slot_hotkeys_wait_for_ready_curation() {
        crate::ui::native_test!(|| {
            use crate::controller::state::RegistryStatus;
            use crate::domain::connection::status::ObsStatus;
            use crate::domain::program::deck::DeckSlot;
            let (nav, _stack, _runtime, _events) = crate::ui::test_support::navigation();
            nav.update(|state| {
                state.obs_status = ObsStatus::Connected {
                    obs_version: "fixture".into(),
                };
                state.scope.set_collection(Some("Fixture"));
                state.scene_inventory.scenes = vec![crate::domain::program::scene::Scene {
                    uuid: None,
                    id: "Main".into(),
                }];
                state.registry.scenes.insert(
                    "Main".into(),
                    crate::storage::registry::SceneEntry {
                        role: Some(crate::domain::program::role::SceneRole::Primary),
                        ..Default::default()
                    },
                );
                let mut snapshot = crate::domain::workspace::source::ControlSnapshot::default();
                snapshot.studio.mode = crate::domain::program::studio::StudioMode::Off;
                state.workspace.snapshot = Some(snapshot);
                state.workspace.observed_at = Some(Instant::now());
                state.workspace.observe_scene_controls();
            })
            .expect("AppState is not borrowed");
            let live = Rc::new(crate::ui::pages::live::build(nav.clone()));
            let hotkeys = SceneHotkeyConfig::default();
            let empty_slot = fl!(LANGUAGE_LOADER, "hotkey-hint-empty-slot", slot = "1");
            let pending_scene = || nav.read(|state| state.workspace.pending_scene.clone());
            for status in [
                RegistryStatus::Loading,
                RegistryStatus::Unavailable,
                RegistryStatus::Failed("corrupt show-workspaces.json".into()),
                RegistryStatus::QueueFull,
            ] {
                nav.update(|state| state.show_registry.status = status.clone())
                    .expect("AppState is not borrowed");
                apply_outcome(
                    &nav,
                    &live,
                    &hotkeys,
                    HotkeyOutcome::Activate(DeckSlot::FIRST),
                );
                assert_eq!(pending_scene(), None, "{status:?} curation admitted a slot");
                assert_eq!(live.hotkey_hint.text(), empty_slot);
            }

            nav.update(|state| state.show_registry.status = RegistryStatus::Ready)
                .expect("AppState is not borrowed");
            apply_outcome(
                &nav,
                &live,
                &hotkeys,
                HotkeyOutcome::Activate(DeckSlot::FIRST),
            );
            assert_eq!(pending_scene().as_deref(), Some("Main"));
        });
    }

    /// GTK auto-repeat emits `key-pressed` again while a key is held. One
    /// physical press must switch Program once, not once per repeat.
    #[test]
    #[ignore = "requires a native GTK display"]
    fn native_held_slot_hotkey_switches_once() {
        crate::ui::native_test!(|| {
            use crate::controller::state::RegistryStatus;
            use crate::domain::connection::status::ObsStatus;
            let (nav, _stack, _runtime, _events) = crate::ui::test_support::navigation();
            nav.update(|state| {
                state.obs_status = ObsStatus::Connected {
                    obs_version: "fixture".into(),
                };
                state.current_page = Page::Live;
                state.show_registry.status = RegistryStatus::Ready;
                state.scope.set_collection(Some("Fixture"));
                state.scene_inventory.scenes = vec![crate::domain::program::scene::Scene {
                    uuid: None,
                    id: "Main".into(),
                }];
                state.registry.scenes.insert(
                    "Main".into(),
                    crate::storage::registry::SceneEntry {
                        role: Some(crate::domain::program::role::SceneRole::Primary),
                        ..Default::default()
                    },
                );
                let mut snapshot = crate::domain::workspace::source::ControlSnapshot::default();
                snapshot.studio.mode = crate::domain::program::studio::StudioMode::Off;
                state.workspace.snapshot = Some(snapshot);
                state.workspace.observed_at = Some(Instant::now());
                state.workspace.observe_scene_controls();
            })
            .expect("AppState is not borrowed");
            let window = adw::ApplicationWindow::builder().build();
            let live = Rc::new(crate::ui::pages::live::build(nav.clone()));
            install(&window, &nav, live.clone(), &adw::ToastOverlay::new());
            let controllers = window.observe_controllers();
            let keys = (0..controllers.n_items())
                .filter_map(|index| controllers.item(index))
                .find_map(|object| object.downcast::<gtk4::EventControllerKey>().ok())
                .expect("hotkeys installed a key controller");
            let ctrl = gdk::ModifierType::CONTROL_MASK;
            let press =
                || keys.emit_by_name::<bool>("key-pressed", &[&gdk::Key::_1, &10u32, &ctrl]);
            let release =
                || keys.emit_by_name::<()>("key-released", &[&gdk::Key::_1, &10u32, &ctrl]);
            let switches = || nav.read(|state| state.workspace.sequence.get());
            let before = switches();
            assert!(press(), "the first press is a scene shortcut");
            let after_press = switches();
            assert_ne!(after_press, before, "the first press switches Program");
            assert!(press(), "a repeat stays consumed");
            assert!(press(), "a repeat stays consumed");
            assert_eq!(switches(), after_press, "a held key switched Program again");
            release();
            assert!(press(), "a fresh press is a scene shortcut");
            assert_ne!(switches(), after_press, "a fresh press switches Program");
            let none = gdk::ModifierType::empty();
            let arrow =
                || keys.emit_by_name::<bool>("key-pressed", &[&gdk::Key::Down, &116u32, &none]);
            assert!(!arrow(), "a non-shortcut press reaches the focused widget");
            assert!(!arrow(), "a non-shortcut repeat reaches the focused widget");
            window.close();
        });
    }
    #[test]
    #[ignore = "requires a native GTK display"]
    fn native_rearm_keeps_the_new_notice_until_its_own_expiry() {
        crate::ui::native_test!(|| {
            let (nav, _stack, _runtime, _events) = crate::ui::test_support::navigation();
            let live = Rc::new(crate::ui::pages::live::build(nav));
            let notice = "identical notice";
            crate::ui::pages::live::set_hotkey_hint(&live, Some(notice));
            expire_notice(&live, Duration::from_millis(30));
            crate::ui::test_support::pump(Duration::from_millis(15));
            crate::ui::pages::live::set_hotkey_hint(&live, Some(notice));
            expire_notice(&live, Duration::from_millis(100));
            crate::ui::test_support::pump(Duration::from_millis(40));
            assert_eq!(live.hotkey_hint.text(), notice);
            crate::ui::test_support::pump(Duration::from_millis(90));
            assert!(!live.hotkey_hint.is_visible());
            crate::ui::pages::live::set_hotkey_hint(&live, Some(notice));
            expire_notice(&live, Duration::from_secs(5));
            let weak = Rc::downgrade(&live);
            drop(live);
            assert!(
                weak.upgrade().is_none(),
                "notice timeout retained the page handle"
            );
        });
    }
}

use super::{AudioTargetScope, OBS_FADER_INVERTED, OBS_FADER_MARKS_DB};
use crate::domain::kernel::scope::ProductionScope;
use crate::domain::test_support::audio::observed_input;

type GainDispatch = (ProductionScope, String, f64);

thread_local! {
    static GAIN_DISPATCHES: std::cell::RefCell<Option<Vec<GainDispatch>>> = const {
        std::cell::RefCell::new(None)
    };
}

// Observe calls at the actual NavigationContext dispatch boundary, not a
// cloned debouncer. No controller/OBS connection is replaced by this hook.
pub(super) fn observe_gain_dispatch(scope: &ProductionScope, input: &str, gain: f64) {
    GAIN_DISPATCHES.with_borrow_mut(|dispatches| {
        if let Some(dispatches) = dispatches {
            dispatches.push((scope.clone(), input.into(), gain));
        }
    });
}

#[test]
#[ignore = "requires a native GTK display"]
fn native_multiple_outstanding_same_input_echoes_preserve_dispatched_gain() {
    crate::ui::native_test!(|| {
        use super::*;
        use crate::ui::test_support::{navigation, pump};
        use gtk4::Button;
        use std::time::Duration;

        fn minus_button(widget: &gtk4::Widget) -> Option<Button> {
            if let Some(button) = widget.downcast_ref::<Button>() {
                if button.label().as_deref() == Some("-") {
                    return Some(button.clone());
                }
            }
            let mut child = widget.first_child();
            while let Some(widget) = child {
                if let Some(button) = minus_button(&widget) {
                    return Some(button);
                }
                child = widget.next_sibling();
            }
            None
        }

        let (nav, _stack, _runtime, _events) = navigation();
        {
            let mut state = nav.state.borrow_mut();
            state.obs_status = ObsStatus::Connected {
                obs_version: "fixture".into(),
            };
            state.scope.set_collection(Some("Fixture"));
        }
        let input = observed_input("Mic", false, 1.0, 0.0);
        for compact in [false, true] {
            for immediate_b in [false, true] {
                for reverse_echoes in [false, true] {
                    GAIN_DISPATCHES.with_borrow_mut(|log| *log = Some(Vec::new()));
                    let scope = nav.state.borrow().workflow_scope().clone();
                    let card = if compact {
                        build_compact(&input, nav.clone(), true)
                    } else {
                        build(&input, nav.clone())
                    };
                    let a = f64::from(VolumeDb::clamped(-6.0).to_gain());
                    card.vol_scale.set_value(-6.0);
                    pump(VOLUME_SLIDER_DEBOUNCE + Duration::from_millis(30));
                    let b_db = if immediate_b {
                        minus_button(card.root.upcast_ref()).unwrap().emit_clicked();
                        -7.0
                    } else {
                        card.vol_scale.set_value(-9.0);
                        pump(VOLUME_SLIDER_DEBOUNCE + Duration::from_millis(30));
                        -9.0
                    };
                    let b = f64::from(VolumeDb::clamped(b_db).to_gain());
                    let assert_dispatched = |gains: &[f64]| {
                        GAIN_DISPATCHES.with_borrow(|log| {
                            let log = log.as_ref().unwrap();
                            assert_eq!(log.len(), gains.len(), "unexpected volume dispatch count");
                            for ((sent_scope, input, gain), expected) in log.iter().zip(gains) {
                                assert_eq!(sent_scope, &scope);
                                assert_eq!(input, "Mic");
                                assert!(
                                    (gain - expected).abs() < 1e-12,
                                    "wrong dispatched gain: {gain} != {expected}"
                                );
                            }
                        });
                    };
                    assert_dispatched(&[a, b]);

                    card.vol_scale.set_value(-12.0);
                    for echo in if reverse_echoes { [b, a] } else { [a, b] } {
                        let echo = f64::from(echo as f32);
                        card.update_volume(LinearGain::new(echo), LinearGain::new(echo).to_db());
                        assert_eq!(
                            card.vol_scale.value(),
                            -12.0,
                            "own echo moved the newer same-input fader"
                        );
                        assert_eq!(card.db_label.text(), "-12.0 dB");
                        assert!(
                            card.volume_debounce_source.borrow().is_some(),
                            "own echo cancelled C's timer"
                        );
                    }
                    pump(VOLUME_SLIDER_DEBOUNCE + Duration::from_millis(30));
                    let c = f64::from(VolumeDb::clamped(-12.0).to_gain());
                    assert_dispatched(&[a, b, c]);

                    // Unmatched actual external observations still win.
                    card.vol_scale.set_value(-15.0);
                    card.update_volume(VolumeDb::clamped(-3.0).to_gain(), Decibels::new(-3.0));
                    assert!((card.vol_scale.value() + 3.0).abs() < 0.0001);
                    assert!(card.volume_debounce_source.borrow().is_none());
                    pump(VOLUME_SLIDER_DEBOUNCE + Duration::from_millis(30));
                    assert_dispatched(&[a, b, c]);

                    // Scope invalidation must not dispatch even with retained sends.
                    card.vol_scale.set_value(-18.0);
                    nav.state.borrow_mut().workspace.epoch.advance();
                    pump(VOLUME_SLIDER_DEBOUNCE + Duration::from_millis(30));
                    assert!(card.volume_debounce_source.borrow().is_none());
                    assert_dispatched(&[a, b, c]);
                    GAIN_DISPATCHES.with_borrow_mut(|log| *log = None);
                }
            }
        }
    });
}

#[test]
#[ignore = "requires a native GTK display"]
fn native_same_input_delayed_echo_preserves_pending_gain_and_timer() {
    crate::ui::native_test!(|| {
        use super::*;
        use crate::ui::test_support::{navigation, pump};
        use std::time::Duration;

        let (nav, _stack, _runtime, _events) = navigation();
        {
            let mut state = nav.state.borrow_mut();
            state.obs_status = ObsStatus::Connected {
                obs_version: "fixture".into(),
            };
            state.scope.set_collection(Some("Fixture"));
        }
        let input = observed_input("Mic", false, 1.0, 0.0);
        for compact in [false, true] {
            let card = if compact {
                build_compact(&input, nav.clone(), true)
            } else {
                build(&input, nav.clone())
            };
            card.vol_scale.set_value(-6.0);
            pump(VOLUME_SLIDER_DEBOUNCE + Duration::from_millis(30));
            assert!(card.volume_debounce_source.borrow().is_none());
            card.vol_scale.set_value(-9.0);
            let sent = f64::from(f64::from(VolumeDb::clamped(-6.0).to_gain()) as f32);
            card.update_volume(LinearGain::new(sent), LinearGain::new(sent).to_db());
            assert_eq!(
                card.vol_scale.value(),
                -9.0,
                "older same-input echo moved the fader"
            );
            assert_eq!(card.db_label.text(), "-9.0 dB");
            assert!(
                card.volume_debounce_source.borrow().is_some(),
                "older echo cancelled the newer timer"
            );
            pump(VOLUME_SLIDER_DEBOUNCE + Duration::from_millis(30));
            assert!(card.volume_debounce_source.borrow().is_none());
            let mut sent_state = card.volume_debouncer.borrow().clone();
            sent_state.queue(VolumeDb::clamped(-9.0).to_gain());
            assert_eq!(sent_state.take_due(), None, "newer gain was not sent");

            card.vol_scale.set_value(-12.0);
            let external = f64::from(VolumeDb::clamped(-3.0).to_gain());
            card.update_volume(LinearGain::new(external), Decibels::new(-3.0));
            assert!((card.vol_scale.value() + 3.0).abs() < 0.0001);
            assert!(card.volume_debounce_source.borrow().is_none());
            assert_eq!(card.volume_debouncer.borrow_mut().take_due(), None);

            card.vol_scale.set_value(-15.0);
            card.set_available(false);
            pump(VOLUME_SLIDER_DEBOUNCE + Duration::from_millis(30));
            assert!(card.volume_debounce_source.borrow().is_none());
            assert_eq!(
                card.volume_debouncer.borrow_mut().take_due(),
                None,
                "unavailable input retained an unsent gain"
            );
            assert!((card.vol_scale.value() + 3.0).abs() < 0.0001);
            card.set_available(true);
            card.update_volume(LinearGain::new(external), Decibels::new(-3.0));
            assert!((card.vol_scale.value() + 3.0).abs() < 0.0001);
            card.vol_scale.set_value(-15.0);
            nav.state.borrow_mut().workspace.epoch.advance();
            pump(VOLUME_SLIDER_DEBOUNCE + Duration::from_millis(30));
            assert!(card.volume_debounce_source.borrow().is_none());
            assert_eq!(
                card.volume_debouncer.borrow_mut().take_due(),
                Some(VolumeDb::clamped(-15.0).to_gain()),
                "stale scope consumed a send"
            );
            let root = card.root.downgrade();
            drop(card);
            pump(Duration::from_millis(10));
            assert!(root.upgrade().is_none());
        }
    });
}

#[test]
fn audio_callbacks_reject_another_session_collection_and_endpoint() {
    let scope = ProductionScope {
        endpoint: "obs:4455".into(),
        collection: "Show".into(),
    };
    let binding = AudioTargetScope {
        epoch: 3,
        scope: scope.clone(),
    };
    assert!(binding.accepts(3, &scope, true));
    assert!(!binding.accepts(4, &scope, true));
    assert!(!binding.accepts(3, &scope, false));
    assert!(!binding.accepts(
        3,
        &ProductionScope {
            endpoint: "other:4455".into(),
            ..scope.clone()
        },
        true
    ));
    assert!(!binding.accepts(
        3,
        &ProductionScope {
            collection: "Other".into(),
            ..scope
        },
        true
    ));
}

#[test]
fn obs_fader_marks_start_at_unity_and_descend() {
    assert_eq!(OBS_FADER_MARKS_DB.first(), Some(&(0.0, "0")));
    assert_eq!(OBS_FADER_MARKS_DB.last(), Some(&(-60.0, "-60")));
    assert!(OBS_FADER_MARKS_DB.iter().all(|(db, _)| *db <= 0.0));
    assert!(OBS_FADER_MARKS_DB
        .windows(2)
        .all(|pair| pair[0].0 > pair[1].0));
}

#[test]
fn obs_fader_is_inverted_so_unity_is_at_the_top() {
    const { assert!(OBS_FADER_INVERTED) };
}

/// Classes GTK adds from a widget's own content rather than from this card.
const GTK_CONTENT_CLASSES: [&str; 4] = ["image-button", "text-button", "toggle", "popup"];

/// The card's top three levels, one line per widget, indented by depth:
/// type, `#name` when set, then the card's CSS classes.
fn card_outline(root: &gtk4::Widget) -> Vec<String> {
    fn visit(widget: &gtk4::Widget, depth: usize, lines: &mut Vec<String>) {
        use gtk4::prelude::*;
        let kind = widget.type_().name();
        let mut line = format!("{}{kind}", "  ".repeat(depth));
        if widget.widget_name() != kind {
            line.push_str(&format!("#{}", widget.widget_name()));
        }
        for class in widget.css_classes() {
            if !GTK_CONTENT_CLASSES.contains(&class.as_str()) {
                line.push_str(&format!(".{class}"));
            }
        }
        lines.push(line);
        if depth == 2 {
            return;
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            visit(&current, depth + 1, lines);
            child = current.next_sibling();
        }
    }
    let mut lines = Vec::new();
    visit(root, 0, &mut lines);
    lines
}

/// The `+`, reset and `-` buttons under `root`, in order.
fn fine_control_buttons(root: &gtk4::Widget) -> Vec<gtk4::Button> {
    use gtk4::prelude::*;
    let controls = crate::ui::test_support::find_where(root, |widget| {
        widget.has_css_class("audio-fine-controls")
    })
    .expect("fine controls");
    let mut buttons = Vec::new();
    let mut child = controls.first_child();
    while let Some(widget) = child {
        child = widget.next_sibling();
        buttons.push(
            widget
                .downcast::<gtk4::Button>()
                .expect("fine control button"),
        );
    }
    buttons
}

/// Tooltips of the `+`, reset and `-` buttons under `root`, in order.
fn fine_control_tooltips(root: &gtk4::Widget) -> Vec<String> {
    use gtk4::prelude::*;
    fine_control_buttons(root)
        .iter()
        .map(|button| button.tooltip_text().unwrap_or_default().to_string())
        .collect()
}

/// Number of `SetInputVolume` commands sent since recording started.
fn recorded_gain_dispatches() -> usize {
    GAIN_DISPATCHES.with_borrow(|log| log.as_ref().expect("recording gain dispatches").len())
}

#[test]
#[ignore = "requires a native GTK display"]
fn native_rejected_echo_is_not_the_level_restored_when_the_card_greys_out() {
    crate::ui::native_test!(|| {
        use super::*;
        use crate::domain::connection::status::ObsStatus;
        use crate::ui::test_support::{navigation, pump};

        let (nav, _stack, _runtime, _events) = navigation();
        nav.state.borrow_mut().obs_status = ObsStatus::Connected {
            obs_version: "fixture".into(),
        };
        nav.state.borrow_mut().scope.set_collection(Some("Fixture"));
        let card = build(&observed_input("Mic", false, 1.0, 0.0), nav);
        card.vol_scale.set_value(-6.0);
        pump(VOLUME_SLIDER_DEBOUNCE + std::time::Duration::from_millis(30));
        card.vol_scale.set_value(-9.0);
        let sent = f64::from(f64::from(VolumeDb::clamped(-6.0).to_gain()) as f32);
        card.update_volume(LinearGain::new(sent), LinearGain::new(sent).to_db());
        assert_eq!(card.vol_scale.value(), -9.0);
        card.set_available(false);
        assert_eq!(card.vol_scale.value(), 0.0);
        assert_eq!(card.db_label.text(), "0.0 dB");
    });
}

#[test]
#[ignore = "requires a native GTK display"]
fn native_locked_mixer_card_fine_controls_send_no_volume() {
    crate::ui::native_test!(|| {
        use super::*;
        use crate::ui::test_support::{expect_named, navigation};
        let (nav, _stack, _runtime, _events) = navigation();
        {
            let mut state = nav.state.borrow_mut();
            state.obs_status = ObsStatus::Connected {
                obs_version: "fixture".into(),
            };
            state.scope.set_collection(Some("Fixture"));
        }
        let input = observed_input("Mic", false, 0.5, -6.0);
        GAIN_DISPATCHES.with_borrow_mut(|log| *log = Some(Vec::new()));

        // Locked by the operator on this card, then rebuilt already locked.
        let toggled = build(&input, nav.clone());
        let toggled_root: &gtk4::Widget = toggled.root.upcast_ref();
        let lock = expect_named::<ToggleButton>(toggled_root, "audio-mute-Mic")
            .next_sibling()
            .and_downcast::<ToggleButton>()
            .expect("lock button");
        lock.set_active(true);
        let rebuilt = build(&input, nav.clone());

        for card in [&toggled, &rebuilt] {
            let root: &gtk4::Widget = card.root.upcast_ref();
            let level = card.vol_scale.value();
            for button in fine_control_buttons(root) {
                assert!(!button.is_sensitive(), "locked fine control is clickable");
                button.emit_clicked();
            }
            assert_eq!(recorded_gain_dispatches(), 0, "locked card sent a volume");
            assert_eq!(card.vol_scale.value(), level, "locked fader moved");
            assert_eq!(card.db_label.text(), "-6.0 dB");
        }

        lock.set_active(false);
        let minus = fine_control_buttons(toggled_root).pop().expect("minus");
        assert!(minus.is_sensitive());
        minus.emit_clicked();
        assert_eq!(
            recorded_gain_dispatches(),
            1,
            "unlocked card sent no volume"
        );
        GAIN_DISPATCHES.with_borrow_mut(|log| *log = None);
    });
}

/// Compact Live cards do not honor the mixer lock; this pins that until the
/// behavior is decided, so the full-card fix cannot change it by accident.
#[test]
#[ignore = "requires a native GTK display"]
fn native_compact_card_fine_controls_ignore_the_mixer_lock() {
    crate::ui::native_test!(|| {
        use super::*;
        use crate::ui::test_support::navigation;
        let (nav, _stack, _runtime, _events) = navigation();
        {
            let mut state = nav.state.borrow_mut();
            state.obs_status = ObsStatus::Connected {
                obs_version: "fixture".into(),
            };
            state.scope.set_collection(Some("Fixture"));
            state.mixer_session.locked_inputs.insert("Mic".into());
        }
        let input = observed_input("Mic", false, 0.5, -6.0);
        GAIN_DISPATCHES.with_borrow_mut(|log| *log = Some(Vec::new()));

        let card = build_compact(&input, nav.clone(), true);
        let buttons = fine_control_buttons(card.root.upcast_ref());
        for button in &buttons {
            assert!(button.is_sensitive());
            button.emit_clicked();
        }
        assert_eq!(recorded_gain_dispatches(), buttons.len());
        GAIN_DISPATCHES.with_borrow_mut(|log| *log = None);
    });
}

fn expected_fine_control_tooltips() -> Vec<String> {
    use crate::{fl, infra::i18n::LANGUAGE_LOADER};
    vec![
        fl!(LANGUAGE_LOADER, "audio-card-fine-plus-tooltip"),
        fl!(LANGUAGE_LOADER, "audio-card-fine-reset-tooltip"),
        fl!(LANGUAGE_LOADER, "audio-card-fine-minus-tooltip"),
    ]
}

#[test]
#[ignore = "requires a native GTK display"]
fn native_mixer_card_keeps_scope_name_level_fader_buttons_and_overflow_in_order() {
    crate::ui::native_test!(|| {
        use super::*;
        use crate::ui::test_support::{expect_named, navigation};
        let (nav, _stack, _runtime, _events) = navigation();
        let input = observed_input("Mic", false, 1.0, 0.0);
        let card = build(&input, nav);
        let root: &gtk4::Widget = card.root.upcast_ref();

        assert_eq!(
            card_outline(root),
            [
                "GtkBox.vertical.card.audio-card",
                "  GtkBox.horizontal.audio-card-scope-bar.audio-scope-active",
                "    GtkBox.horizontal",
                "    GtkLabel.audio-card-scope-label",
                "  GtkLabel.audio-card-title",
                "  GtkLabel.numeric.audio-card-db",
                "  GtkBox.horizontal.audio-fader-row",
                "    GtkScale#audio-fader-Mic.vertical.audio-volume-fader",
                "    GtkDrawingArea.audio-meter",
                "    GtkBox.vertical.audio-meter-labels",
                "  GtkBox.horizontal.audio-card-controls",
                "    GtkToggleButton#audio-mute-Mic.flat.circular",
                "    GtkToggleButton.flat.circular",
                "  GtkBox.horizontal.audio-card-overflow",
                "    GtkMenuButton.flat.icon-picker-button",
                "    GtkBox.horizontal.audio-fine-controls",
            ]
        );
        let title = root
            .first_child()
            .unwrap()
            .next_sibling()
            .and_downcast::<Label>();
        assert_eq!(title.unwrap().text(), "Mic");
        assert_eq!(card.db_label.text(), "0.0 dB");

        let fader = expect_named::<Scale>(root, "audio-fader-Mic");
        let mute = expect_named::<ToggleButton>(root, "audio-mute-Mic");
        let lock = mute.next_sibling().and_downcast::<ToggleButton>().unwrap();
        let picker = root.last_child().unwrap().first_child().unwrap();
        for (control, tooltip) in [
            (
                fader.upcast_ref::<gtk4::Widget>(),
                fl!(LANGUAGE_LOADER, "audio-card-fader-tooltip"),
            ),
            (
                mute.upcast_ref(),
                fl!(LANGUAGE_LOADER, "audio-card-mute-tooltip"),
            ),
            (
                lock.upcast_ref(),
                fl!(LANGUAGE_LOADER, "audio-card-lock-tooltip"),
            ),
        ] {
            assert_eq!(control.tooltip_text().as_deref(), Some(tooltip.as_str()));
            assert!(
                gtk4::test_accessible_has_property(control, gtk4::AccessibleProperty::Label),
                "{tooltip} control has no accessible name"
            );
        }
        assert_eq!(
            picker.tooltip_text().as_deref(),
            Some(fl!(LANGUAGE_LOADER, "mixer-input-icon-tooltip").as_str())
        );
        assert_eq!(
            fine_control_tooltips(root),
            expected_fine_control_tooltips()
        );
    });
}

#[test]
#[ignore = "requires a native GTK display"]
fn native_compact_card_shows_fine_controls_only_while_expanded() {
    crate::ui::native_test!(|| {
        use super::*;
        use crate::ui::test_support::{expect_named, navigation};
        let (nav, _stack, _runtime, _events) = navigation();
        let input = observed_input("Mic", false, 1.0, 0.0);
        let outline = [
            "GtkBox.vertical.live-audio-card",
            "  GtkBox.horizontal",
            "    GtkLabel.audio-card-title",
            "    GtkDrawingArea.audio-meter",
            "    GtkToggleButton#audio-mute-Mic.flat.circular",
            "  GtkBox.horizontal",
            "    GtkScale#audio-fader-Mic.horizontal.audio-volume-fader",
            "    GtkLabel.numeric.audio-card-db",
            "  GtkBox#live-audio-detail.horizontal",
            "    GtkBox.horizontal.audio-fine-controls",
        ];
        for expanded in [false, true] {
            let card = build_compact(&input, nav.clone(), expanded);
            let root: &gtk4::Widget = card.root.upcast_ref();
            assert_eq!(card_outline(root), outline, "expanded: {expanded}");
            let detail = expect_named::<GtkBox>(root, "live-audio-detail");
            assert_eq!(detail.is_visible(), expanded);
            assert_eq!(
                fine_control_tooltips(root),
                expected_fine_control_tooltips()
            );
            for name in ["audio-fader-Mic", "audio-mute-Mic"] {
                assert!(gtk4::test_accessible_has_property(
                    &expect_named::<gtk4::Widget>(root, name),
                    gtk4::AccessibleProperty::Label
                ));
            }

            set_compact_expanded(root, !expanded);
            assert_eq!(detail.is_visible(), !expanded);
        }
    });
}

#[test]
#[ignore = "requires a native GTK display"]
fn native_muted_card_paints_its_mute_button_destructive() {
    crate::ui::native_test!(|| {
        use super::*;
        use crate::ui::test_support::{expect_named, navigation};
        let (nav, _stack, _runtime, _events) = navigation();
        let input = observed_input("Mic", true, 1.0, 0.0);
        for card in [
            build(&input, nav.clone()),
            build_compact(&input, nav.clone(), false),
        ] {
            let mute = expect_named::<ToggleButton>(card.root.upcast_ref(), "audio-mute-Mic");
            assert!(mute.is_active());
            assert!(mute.has_css_class("destructive-action"));
            assert!(mute.has_css_class("circular"));
            assert!(!mute.has_css_class("flat"));
            assert_eq!(
                mute.icon_name().as_deref(),
                Some("audio-volume-muted-symbolic")
            );

            card.update_mute(false);
            assert!(!mute.has_css_class("destructive-action"));
            assert!(mute.has_css_class("flat"));
            assert_eq!(
                mute.icon_name().as_deref(),
                Some("audio-volume-high-symbolic")
            );
        }
    });
}

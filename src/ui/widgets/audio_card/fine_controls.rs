//! The `+1 dB`, reset and `-1 dB` buttons that nudge a card's level.

use adw::prelude::*;
use gtk4::{Align, Box as GtkBox, Button, Orientation};

use super::{apply_volume_change, VolumeChangeContext, VolumeControls, VolumeDispatch};
use crate::domain::audio::gain::Decibels;
use crate::domain::{audio::input::AudioInput, kernel::identity::InputName};
use crate::fl;
use crate::infra::i18n::LANGUAGE_LOADER;
use crate::ui::navigation::NavigationContext;

pub(super) fn build_fine_controls(
    input: &AudioInput,
    controls: &VolumeControls,
    nav: &NavigationContext,
) -> GtkBox {
    let controls_box = GtkBox::builder()
        .orientation(Orientation::Horizontal)
        .spacing(1)
        .halign(Align::Center)
        .valign(Align::Center)
        .build();
    controls_box.add_css_class("audio-fine-controls");

    let plus = Button::builder()
        .label("+")
        .tooltip_text(fl!(LANGUAGE_LOADER, "audio-card-fine-plus-tooltip"))
        .build();
    let reset = Button::builder()
        .icon_name("edit-undo-symbolic")
        .tooltip_text(fl!(LANGUAGE_LOADER, "audio-card-fine-reset-tooltip"))
        .build();
    let minus = Button::builder()
        .label("-")
        .tooltip_text(fl!(LANGUAGE_LOADER, "audio-card-fine-minus-tooltip"))
        .build();

    for button in [&plus, &reset, &minus] {
        button.add_css_class("flat");
        button.add_css_class("circular");
    }

    // The three buttons differ only in what they ask for; everything they need
    // in order to ask is the same.
    connect_volume_action(&plus, &input.id, controls, nav, |nav, id, value, ctx| {
        dispatch_db_adjust(nav, id, value, 1.0, ctx);
    });
    connect_volume_action(&reset, &input.id, controls, nav, |nav, id, _, ctx| {
        apply_volume_change(nav, id, 1.0, VolumeDispatch::Immediate, ctx);
    });
    connect_volume_action(&minus, &input.id, controls, nav, |nav, id, value, ctx| {
        dispatch_db_adjust(nav, id, value, -1.0, ctx);
    });

    controls_box.append(&plus);
    controls_box.append(&reset);
    controls_box.append(&minus);
    controls_box
}

/// Wire one fine-control button to an action on this card's volume.
///
/// The action is handed the current fader value and a `VolumeChangeContext`
/// already set up to block the fader's own signal, so it cannot mistake the
/// value it is writing for one the user just dragged. An insensitive button,
/// such as one frozen by the card's lock, sends nothing even when activated.
fn connect_volume_action(
    button: &Button,
    input_id: &InputName,
    controls: &VolumeControls,
    nav: &NavigationContext,
    action: impl Fn(&NavigationContext, &InputName, f64, VolumeChangeContext<'_>) + 'static,
) {
    button.connect_clicked({
        let nav = nav.clone();
        let input_id = input_id.clone();
        let controls = controls.clone();
        move |button| {
            if !button.is_sensitive() {
                return;
            }
            let context = VolumeChangeContext {
                scope: &controls.scope,
                vol_scale: &controls.scale,
                db_label: &controls.db_label,
                vol_signal_id: Some(controls.signal_id.as_ref()),
                debouncer: &controls.debouncer,
                debounce_source: &controls.debounce_source,
            };
            action(&nav, &input_id, controls.scale.value(), context);
        }
    });
}

fn dispatch_db_adjust(
    nav: &NavigationContext,
    input_id: &InputName,
    current_db: f64,
    delta_db: f64,
    context: VolumeChangeContext<'_>,
) {
    let next_db = Decibels::new(current_db).fader_level().nudged(delta_db);
    apply_volume_change(
        nav,
        input_id,
        next_db.to_gain().into(),
        VolumeDispatch::Immediate,
        context,
    );
}

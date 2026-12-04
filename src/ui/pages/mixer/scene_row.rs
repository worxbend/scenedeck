//! The Mixer scene dropdown: the scene Selected and Pinned modes inspect.

use std::rc::Rc;

use adw::{prelude::*, ComboRow};
use gtk4::StringList;

use super::{
    persist_mixer_selection, request_visible_mixer_scene_audio, MixerRefreshRequestIntent,
    MixerRefreshTracker,
};
use crate::domain::audio::mixer::MixerMode;
use crate::fl;
use crate::infra::i18n::LANGUAGE_LOADER;
use crate::ui::navigation::NavigationContext;

pub(super) fn build_scene_row(
    nav: &NavigationContext,
    scenes: &[crate::domain::program::scene::Scene],
    selected_scene: Option<&str>,
    refresh_tracker: &MixerRefreshTracker,
) -> ComboRow {
    let names: Vec<&str> = scenes.iter().map(|scene| scene.id.as_str()).collect();
    let model = StringList::new(&names);
    let selected = selected_scene
        .and_then(|selected| scenes.iter().position(|scene| scene.id == selected))
        .unwrap_or(0) as u32;

    let row = ComboRow::builder()
        .use_markup(false)
        .title(fl!(LANGUAGE_LOADER, "mixer-scene-row-title"))
        .subtitle(fl!(LANGUAGE_LOADER, "mixer-scene-row-subtitle"))
        .model(&model)
        .selected(selected)
        .build();
    row.add_css_class("scenedeck-combo-row");

    row.connect_selected_notify({
        let nav = nav.clone();
        let refresh_tracker = Rc::downgrade(refresh_tracker);
        let scene_ids: Vec<_> = scenes.iter().map(|scene| scene.id.clone()).collect();
        move |row| {
            let Some(refresh_tracker) = refresh_tracker.upgrade() else {
                return;
            };
            if let Some(scene_id) = scene_ids.get(row.selected() as usize) {
                let mut state = nav.state.borrow_mut();
                state.mixer.selected_scene = Some(scene_id.clone());
                if state.mixer.mode == MixerMode::PinnedScene {
                    state.mixer.pinned_scene = Some(scene_id.clone());
                }
            }
            request_visible_mixer_scene_audio(
                &nav,
                &refresh_tracker,
                MixerRefreshRequestIntent::Explicit,
            );
            persist_mixer_selection(&nav);
            refresh_tracker.refresh();
        }
    });

    row
}

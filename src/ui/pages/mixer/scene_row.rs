//! The Mixer scene dropdown: the scene Selected and Pinned modes inspect.

use std::rc::Rc;

use adw::{prelude::*, ComboRow};
use gtk4::StringList;

use super::{
    persist_mixer_selection, request_visible_mixer_scene_audio, MixerRefreshRequestIntent,
    MixerRefreshTracker,
};
use crate::domain::audio::mixer::MixerMode;
use crate::domain::program::scene::Scene;
use crate::fl;
use crate::infra::i18n::LANGUAGE_LOADER;
use crate::ui::markup;
use crate::ui::navigation::NavigationContext;

/// Row 0 of the scene dropdown stands for "no selected scene". A GTK dropdown
/// always keeps a row selected while its list has items, so without this row
/// the first OBS scene would look chosen, and picking it would change nothing.
pub(super) const UNSET_SCENE_ROW: u32 = 0;

/// The dropdown row showing `selected_scene`. A scene OBS no longer lists has
/// no row, so it shows as unset; the summary row still names it.
pub(super) fn scene_row_position(scenes: &[Scene], selected_scene: Option<&str>) -> u32 {
    selected_scene
        .and_then(|selected| scenes.iter().position(|scene| scene.id == selected))
        .map_or(UNSET_SCENE_ROW, |index| index as u32 + 1)
}

pub(super) fn build_scene_row(
    nav: &NavigationContext,
    scenes: &[Scene],
    selected_scene: Option<&str>,
    refresh_tracker: &MixerRefreshTracker,
) -> ComboRow {
    let unset = fl!(LANGUAGE_LOADER, "mixer-scene-row-unset");
    let labels: Vec<&str> = std::iter::once(unset.as_str())
        .chain(scenes.iter().map(|scene| scene.id.as_str()))
        .collect();
    let model = StringList::new(&labels);

    let row = markup::plain_combo_row()
        .title(fl!(LANGUAGE_LOADER, "mixer-scene-row-title"))
        .subtitle(fl!(LANGUAGE_LOADER, "mixer-scene-row-subtitle"))
        .model(&model)
        .selected(scene_row_position(scenes, selected_scene))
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
            let selected_scene = match row.selected() {
                UNSET_SCENE_ROW => None,
                position => match scene_ids.get((position - 1) as usize) {
                    Some(scene_id) => Some(scene_id.clone()),
                    None => return,
                },
            };
            {
                let mut state = nav.state.borrow_mut();
                if let (MixerMode::PinnedScene, Some(scene_id)) =
                    (state.mixer.mode, &selected_scene)
                {
                    state.mixer.pinned_scene = Some(scene_id.clone());
                }
                state.mixer.selected_scene = selected_scene;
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

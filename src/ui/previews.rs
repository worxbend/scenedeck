//! Visible-only scene stills: widget adapter and bounded GTK texture cache.
//!
//! Which card is due lives in [`scheduler`], which has no GTK types.
mod scheduler;

use crate::{
    controller::command::AppCommand,
    domain::{
        connection::capabilities::ObsCapability,
        connection::status::ObsStatus,
        kernel::{identity::SceneName, scope::ProductionScope},
        revision::Generation,
        workspace::request::ThumbnailRequest,
    },
    ui::{
        navigation::NavigationContext, pages::live::LivePageHandle,
        widgets::scene_card::SceneCardHandle,
    },
};
use gtk4::{gdk, prelude::*};
use scheduler::{CapturePriority, DueScene};
use std::{cell::Cell, collections::HashMap, rc::Rc, time::Instant};

const MAX_IMAGES: usize = 24;

#[derive(Default)]
pub(crate) struct PreviewState {
    scope: Option<(Generation, ProductionScope)>,
    generation: Generation,
    scheduler: scheduler::PreviewScheduler,
    images: HashMap<SceneName, (gdk::Texture, Instant)>,
}

pub(crate) fn install(handle: Rc<LivePageHandle>, nav: NavigationContext) {
    let weak = Rc::downgrade(&handle);
    let last_setting = Cell::new(None::<bool>);
    glib::timeout_add_local(std::time::Duration::from_millis(100), move || {
        let Some(handle) = weak.upgrade() else {
            return glib::ControlFlow::Break;
        };
        let images = nav.state.borrow().config.live.scene_previews;
        if last_setting.replace(Some(images)) != Some(images) {
            let inventory = nav.state.borrow().scene_inventory.clone();
            crate::ui::pages::live::rebuild_scene_cards(&handle, &inventory, &nav);
        }
        for card in handle.scene_cards.borrow().iter() {
            card.fit_image_height(handle.scene_scroll.height());
        }
        tick(&handle, &nav);
        glib::ControlFlow::Continue
    });
}

pub(crate) fn clear(handle: &LivePageHandle, nav: &NavigationContext) {
    let mut cache = handle.previews.borrow_mut();
    if cache.scope.is_some() || cache.scheduler.pending.is_some() || !cache.images.is_empty() {
        cache.generation.advance();
        cache.scope = None;
        cache.scheduler.clear();
        cache.images.clear();
        nav.dispatch(AppCommand::CancelThumbnails);
        for card in handle.scene_cards.borrow().iter() {
            card.picture.set_paintable(gdk::Paintable::NONE);
        }
    }
}

fn visible_window(root: &gtk4::Stack) -> bool {
    root.is_mapped()
        && root
            .root()
            .and_then(|root| root.downcast::<gtk4::Window>().ok())
            .and_then(|window| window.surface())
            .and_then(|surface| surface.downcast::<gdk::Toplevel>().ok())
            .is_none_or(|surface| !surface.state().contains(gdk::ToplevelState::MINIMIZED))
}

fn tick(handle: &LivePageHandle, nav: &NavigationContext) {
    let now = Instant::now();
    let state = nav.state.borrow();
    let (enabled, epoch, supported) = admission(handle, &state);
    let bound = state.workflow_scope();
    if !enabled || !supported || !bound.is_bound() {
        drop(state);
        clear(handle, nav);
        return;
    }
    let stale = handle
        .previews
        .borrow()
        .scope
        .as_ref()
        .is_none_or(|(cached_epoch, cached_scope)| *cached_epoch != epoch || cached_scope != bound);
    let scope = bound.clone();
    drop(state);
    if stale {
        clear(handle, nav);
        handle.previews.borrow_mut().scope = Some((epoch, scope.clone()));
    }
    let mut cache = handle.previews.borrow_mut();
    if cache.scheduler.in_flight(now) {
        return;
    }
    if cache.scheduler.take_expired(now) {
        nav.dispatch(AppCommand::CancelThumbnails);
    }
    if cache.scheduler.cooling_down(now) {
        return;
    }
    let cards = handle.scene_cards.borrow();
    cache
        .scheduler
        .retain(|scene| scene_is_listed(&cards, scene));
    cache
        .images
        .retain(|scene, _| scene_is_listed(&cards, scene));
    let visible = due_scenes(&cards, &handle.scene_scroll);
    let Some(scene) = cache.scheduler.next(&visible, now).cloned() else {
        return;
    };
    let request = ThumbnailRequest {
        epoch,
        generation: cache.generation,
        scope,
        scene,
    };
    cache.scheduler.begin(request.clone(), now);
    nav.dispatch(AppCommand::CaptureThumbnail(request));
}

fn admission(
    handle: &LivePageHandle,
    state: &crate::controller::state::AppState,
) -> (bool, Generation, bool) {
    (
        state.config.live.scene_previews
            && visible_window(&handle.root)
            && handle.root.visible_child_name().as_deref() == Some("live")
            && matches!(state.obs_status, ObsStatus::Connected { .. }),
        state.workspace.epoch,
        state
            .capabilities
            .contains(ObsCapability::GetSourceScreenshot),
    )
}

fn scene_is_listed(cards: &[SceneCardHandle], scene: &SceneName) -> bool {
    cards.iter().any(|card| &card.scene_id == scene)
}

fn due_scenes<'a>(
    cards: &'a [SceneCardHandle],
    scroll: &gtk4::ScrolledWindow,
) -> Vec<DueScene<'a>> {
    cards
        .iter()
        .filter(|card| card_in_view(card, scroll))
        .map(|card| DueScene {
            scene: &card.scene_id,
            rank: capture_rank(card),
        })
        .collect()
}

fn card_in_view(card: &SceneCardHandle, scroll: &gtk4::ScrolledWindow) -> bool {
    card.root.compute_bounds(scroll).is_some_and(|bounds| {
        bounds.y() + bounds.height() > 0.0 && bounds.y() < (scroll.height() as f32)
    })
}

fn capture_rank(card: &SceneCardHandle) -> CapturePriority {
    if card.root.has_css_class("scene-card-active") || card.root.has_css_class("scene-card-preview")
    {
        CapturePriority::Program
    } else {
        CapturePriority::Other
    }
}

pub(crate) fn apply(
    handle: &LivePageHandle,
    nav: &NavigationContext,
    request: ThumbnailRequest,
    result: Result<Vec<u8>, String>,
) {
    let state = nav.state.borrow();
    let mut cache = handle.previews.borrow_mut();
    if !state.config.live.scene_previews
        || !visible_window(&handle.root)
        || !matches!(state.obs_status, ObsStatus::Connected { .. })
        || request.epoch != state.workspace.epoch
        || !request.scope.matches(state.workflow_scope())
        || !cache.scheduler.is_pending(&request)
    {
        return;
    }
    cache.scheduler.clear_pending();
    let Some(card_index) = handle
        .scene_cards
        .borrow()
        .iter()
        .position(|card| card.scene_id == request.scene)
    else {
        return;
    };
    let texture = result
        .ok()
        .and_then(|bytes| gdk::Texture::from_bytes(&glib::Bytes::from_owned(bytes)).ok());
    if let Some(texture) = texture {
        cache.scheduler.note_loaded(&request.scene);
        if !cache.images.contains_key(&request.scene) && cache.images.len() >= MAX_IMAGES {
            if let Some(oldest) = cache
                .images
                .iter()
                .min_by_key(|(_, (_, at))| *at)
                .map(|(scene, _)| scene.clone())
            {
                cache.images.remove(&oldest);
                for card in handle
                    .scene_cards
                    .borrow()
                    .iter()
                    .filter(|card| card.scene_id == oldest)
                {
                    card.picture.set_paintable(gdk::Paintable::NONE);
                }
            }
        }
        handle.scene_cards.borrow()[card_index]
            .picture
            .set_paintable(Some(&texture));
        cache
            .images
            .insert(request.scene, (texture, Instant::now()));
    } else {
        // A failed still does not invalidate OBS command freshness.
        cache.scheduler.note_failed(&request.scene);
        cache.images.remove(&request.scene);
        handle.scene_cards.borrow()[card_index]
            .picture
            .set_paintable(gdk::Paintable::NONE);
    }
}

/// Reuse current-session images when a deliberate registry/preference rebuild occurs.
pub(crate) fn restore(handle: &LivePageHandle, nav: &NavigationContext) {
    let state = nav.state.borrow();
    let cache = handle.previews.borrow();
    if !state.config.live.scene_previews
        || !cache.scope.as_ref().is_some_and(|(epoch, scope)| {
            *epoch == state.workspace.epoch && scope == state.workflow_scope()
        })
    {
        return;
    }
    for card in handle.scene_cards.borrow().iter() {
        if let Some((texture, _)) = cache.images.get(&card.scene_id) {
            card.picture.set_paintable(Some(texture));
        }
    }
}

#[cfg(test)]
mod scheduler_tests;

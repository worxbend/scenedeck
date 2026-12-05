//! Deck slots: which scene each Live shortcut slot switches to.
//!
//! A slot is a live-switchable scene's position in display order. Search, deck
//! filters and favorites decide which cards Live shows and in what order, but
//! never which slot a scene holds, so a shortcut keeps its scene while the
//! operator searches.

use crate::domain::kernel::identity::SceneName;
use crate::domain::program::role::SceneRole;

/// One scene OBS reports, with what the show curation says about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DeckScene {
    pub(crate) name: SceneName,
    /// `None` when the curation has not assigned a role.
    pub(crate) role: Option<SceneRole>,
    pub(crate) favorite: bool,
    /// Whether the current search and deck filter keep this scene.
    pub(crate) matches_filter: bool,
}

/// The scenes OBS reports, in the curation's display order.
///
/// The curation store builds it; Program reads it to assign deck slots.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct SceneDeckView {
    scenes: Vec<DeckScene>,
}

/// A scene card on Live: the scene and the shortcut slot it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DeckSlot {
    pub(crate) slot: usize,
    pub(crate) scene: SceneName,
}

impl SceneDeckView {
    /// A view over `scenes`, which must already be in display order.
    pub(crate) fn new(scenes: Vec<DeckScene>) -> Self {
        Self { scenes }
    }

    /// Whether any scene holds a slot, whatever the filter shows.
    pub(crate) fn has_slots(&self) -> bool {
        self.slotted().next().is_some()
    }

    /// Scene bound to `slot`, or `None` when that slot is empty.
    pub(crate) fn scene_for_slot(&self, slot: usize) -> Option<&SceneName> {
        self.slotted().nth(slot).map(|scene| &scene.name)
    }

    /// Cards Live shows: slotted scenes the filter keeps, favorites first.
    ///
    /// Within favorites and within the rest, cards keep slot order.
    pub(crate) fn visible_slots(&self) -> Vec<DeckSlot> {
        let mut visible: Vec<_> = self
            .slotted()
            .enumerate()
            .filter(|(_, scene)| scene.matches_filter)
            .collect();
        visible.sort_by_key(|(_, scene)| !scene.favorite);
        visible
            .into_iter()
            .map(|(slot, scene)| DeckSlot {
                slot,
                scene: scene.name.clone(),
            })
            .collect()
    }

    /// Scenes that hold a slot, in slot order.
    fn slotted(&self) -> impl Iterator<Item = &DeckScene> {
        self.scenes
            .iter()
            .filter(|scene| scene.role.is_some_and(SceneRole::is_live_switchable))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(name: &str, role: Option<SceneRole>) -> DeckScene {
        DeckScene {
            name: name.into(),
            role,
            favorite: false,
            matches_filter: true,
        }
    }

    fn primary(name: &str) -> DeckScene {
        scene(name, Some(SceneRole::Primary))
    }

    fn slot(slot: usize, scene: &str) -> DeckSlot {
        DeckSlot {
            slot,
            scene: scene.into(),
        }
    }

    fn slotted_names(view: &SceneDeckView) -> Vec<&str> {
        (0..)
            .map_while(|slot| view.scene_for_slot(slot))
            .map(SceneName::as_str)
            .collect()
    }

    #[test]
    fn slots_follow_the_display_order() {
        let view = SceneDeckView::new(vec![primary("Break"), primary("Camera"), primary("Slides")]);

        assert_eq!(slotted_names(&view), ["Break", "Camera", "Slides"]);
        assert_eq!(view.scene_for_slot(3), None);
    }

    #[test]
    fn only_live_switchable_scenes_hold_slots() {
        let view = SceneDeckView::new(vec![
            primary("Camera"),
            scene("Overlay", Some(SceneRole::Module)),
            scene("Unassigned", None),
            primary("Slides"),
        ]);

        assert_eq!(slotted_names(&view), ["Camera", "Slides"]);
        assert_eq!(view.visible_slots(), [slot(0, "Camera"), slot(1, "Slides")]);
    }

    #[test]
    fn a_view_without_switchable_scenes_has_no_slots() {
        let view = SceneDeckView::new(vec![scene("Overlay", Some(SceneRole::Module))]);

        assert!(!view.has_slots());
        assert!(view.visible_slots().is_empty());
        assert!(!SceneDeckView::default().has_slots());
    }

    #[test]
    fn favorites_lead_the_cards_without_moving_their_slots() {
        let view = SceneDeckView::new(vec![
            primary("Camera"),
            primary("Interview"),
            DeckScene {
                favorite: true,
                ..primary("Slides")
            },
            DeckScene {
                favorite: true,
                ..primary("Break")
            },
        ]);

        assert_eq!(
            view.visible_slots(),
            [
                slot(2, "Slides"),
                slot(3, "Break"),
                slot(0, "Camera"),
                slot(1, "Interview"),
            ]
        );
        assert_eq!(
            view.scene_for_slot(2).map(SceneName::as_str),
            Some("Slides")
        );
    }

    #[test]
    fn the_filter_hides_cards_but_keeps_every_slot_bound() {
        let view = SceneDeckView::new(vec![
            DeckScene {
                matches_filter: false,
                ..primary("Camera")
            },
            primary("Slides"),
        ]);

        assert!(view.has_slots());
        assert_eq!(view.visible_slots(), [slot(1, "Slides")]);
        assert_eq!(
            view.scene_for_slot(0).map(SceneName::as_str),
            Some("Camera")
        );
    }
}

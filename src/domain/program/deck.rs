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

/// A deck slot: a live-switchable scene's position in slot order, from 0.
///
/// The first [`DeckSlot::DIGIT_KEYS`] slots are reached by a digit key; later
/// slots still hold their scene but have no shortcut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DeckSlot(usize);

impl DeckSlot {
    /// Number of slots a digit key reaches: `1`–`9` then `0`.
    pub(crate) const DIGIT_KEYS: usize = 10;
    /// The first slot.
    pub(crate) const FIRST: Self = Self(0);
    /// The last slot a digit key reaches.
    pub(crate) const LAST_WITH_DIGIT: Self = Self(Self::DIGIT_KEYS - 1);

    /// The slot at `index`, counted from 0.
    pub(crate) const fn new(index: usize) -> Self {
        Self(index)
    }

    /// Position in slot order, counted from 0.
    pub(crate) const fn index(self) -> usize {
        self.0
    }

    /// Position the operator reads, counted from 1.
    pub(crate) const fn number(self) -> usize {
        self.0 + 1
    }

    /// Slot a digit key reaches, or `None` when the digit has no slot.
    ///
    /// `1`–`9` reach the first nine slots and `0` the tenth, matching the row
    /// of digits on a keyboard rather than their numeric value.
    pub(crate) const fn for_digit(digit: u8) -> Option<Self> {
        match digit {
            1..=9 => Some(Self(digit as usize - 1)),
            0 => Some(Self::LAST_WITH_DIGIT),
            _ => None,
        }
    }

    /// Digit key that reaches this slot, or `None` past [`Self::LAST_WITH_DIGIT`].
    pub(crate) const fn digit(self) -> Option<u8> {
        match self.0 {
            0..=8 => Some(self.0 as u8 + 1),
            9 => Some(0),
            _ => None,
        }
    }
}

/// A scene card on Live: the scene and the deck slot it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DeckCard {
    pub(crate) slot: DeckSlot,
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
    pub(crate) fn scene_for_slot(&self, slot: DeckSlot) -> Option<&SceneName> {
        self.slotted().nth(slot.index()).map(|scene| &scene.name)
    }

    /// Cards Live shows: slotted scenes the filter keeps, favorites first.
    ///
    /// Within favorites and within the rest, cards keep slot order.
    pub(crate) fn visible_cards(&self) -> Vec<DeckCard> {
        let mut visible: Vec<_> = self
            .slotted()
            .enumerate()
            .filter(|(_, scene)| scene.matches_filter)
            .collect();
        visible.sort_by_key(|(_, scene)| !scene.favorite);
        visible
            .into_iter()
            .map(|(index, scene)| DeckCard {
                slot: DeckSlot::new(index),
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

    fn card(slot: usize, scene: &str) -> DeckCard {
        DeckCard {
            slot: DeckSlot::new(slot),
            scene: scene.into(),
        }
    }

    fn slotted_names(view: &SceneDeckView) -> Vec<&str> {
        (0..)
            .map_while(|index| view.scene_for_slot(DeckSlot::new(index)))
            .map(SceneName::as_str)
            .collect()
    }

    #[test]
    fn digits_reach_slots_with_zero_last() {
        assert_eq!(DeckSlot::for_digit(1), Some(DeckSlot::FIRST));
        assert_eq!(DeckSlot::for_digit(9), Some(DeckSlot::new(8)));
        assert_eq!(DeckSlot::for_digit(0), Some(DeckSlot::LAST_WITH_DIGIT));
        assert_eq!(DeckSlot::for_digit(10), None);
    }

    #[test]
    fn slots_round_trip_through_digits() {
        for index in 0..DeckSlot::DIGIT_KEYS {
            let slot = DeckSlot::new(index);
            let digit = slot.digit().unwrap();
            assert_eq!(DeckSlot::for_digit(digit), Some(slot));
        }
        assert_eq!(DeckSlot::new(DeckSlot::DIGIT_KEYS).digit(), None);
    }

    #[test]
    fn slot_numbers_count_from_one() {
        assert_eq!(DeckSlot::FIRST.number(), 1);
        assert_eq!(DeckSlot::LAST_WITH_DIGIT.number(), 10);
    }

    #[test]
    fn slots_follow_the_display_order() {
        let view = SceneDeckView::new(vec![primary("Break"), primary("Camera"), primary("Slides")]);

        assert_eq!(slotted_names(&view), ["Break", "Camera", "Slides"]);
        assert_eq!(view.scene_for_slot(DeckSlot::new(3)), None);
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
        assert_eq!(view.visible_cards(), [card(0, "Camera"), card(1, "Slides")]);
    }

    #[test]
    fn a_view_without_switchable_scenes_has_no_slots() {
        let view = SceneDeckView::new(vec![scene("Overlay", Some(SceneRole::Module))]);

        assert!(!view.has_slots());
        assert!(view.visible_cards().is_empty());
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
            view.visible_cards(),
            [
                card(2, "Slides"),
                card(3, "Break"),
                card(0, "Camera"),
                card(1, "Interview"),
            ]
        );
        assert_eq!(
            view.scene_for_slot(DeckSlot::new(2)).map(SceneName::as_str),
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
        assert_eq!(view.visible_cards(), [card(1, "Slides")]);
        assert_eq!(
            view.scene_for_slot(DeckSlot::FIRST).map(SceneName::as_str),
            Some("Camera")
        );
    }
}

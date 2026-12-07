//! Portable scene views stored alongside each workspace's curation.

use serde::{Deserialize, Serialize};

use super::{SceneEntry, SceneRegistry};
use crate::domain::program::deck::{DeckScene, SceneDeckView};
use crate::domain::program::scene::SceneInventory;

pub(in crate::storage::registry) fn deserialize_decks<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<std::collections::BTreeMap<String, SceneFilter>, D::Error> {
    let decks = std::collections::BTreeMap::<String, SceneFilter>::deserialize(deserializer)?;
    let mut seen = std::collections::HashSet::new();
    if decks
        .keys()
        .any(|name| name.trim().is_empty() || !seen.insert(name.trim().to_lowercase()))
    {
        return Err(serde::de::Error::custom(
            "deck names must be nonempty and unique",
        ));
    }
    Ok(decks)
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SceneFilter {
    #[serde(default)]
    pub query: String,
    #[serde(default)]
    pub favorites_only: bool,
}

impl SceneFilter {
    pub(crate) fn is_active(&self) -> bool {
        !self.query.trim().is_empty() || self.favorites_only
    }

    fn matches(&self, name: &str, entry: Option<&SceneEntry>) -> bool {
        if self.favorites_only && !entry.is_some_and(|entry| entry.favorite) {
            return false;
        }
        if self.query.trim().is_empty() {
            return true;
        }
        let mut haystack = name.to_lowercase();
        if let Some(entry) = entry {
            for tag in &entry.tags {
                haystack.push('\n');
                haystack.push_str(&tag.to_lowercase());
            }
        }
        self.query
            .to_lowercase()
            .split_whitespace()
            .all(|term| haystack.contains(term))
    }
}

impl SceneRegistry {
    pub(crate) fn scene_matches_filter(&self, name: &str) -> bool {
        self.scene_filter.matches(name, self.scenes.get(name))
    }

    /// Replace the current view; reports whether it changed.
    pub(crate) fn set_scene_filter(&mut self, filter: SceneFilter) -> bool {
        if self.scene_filter == filter {
            return false;
        }
        self.scene_filter = filter;
        true
    }

    /// Save a uniquely named view; duplicate names require an explicit removal.
    pub(crate) fn save_deck(&mut self, name: &str, filter: SceneFilter) -> bool {
        if !self.can_save_deck(name) {
            return false;
        }
        self.decks.insert(name.trim().to_owned(), filter);
        true
    }

    pub(crate) fn can_save_deck(&self, name: &str) -> bool {
        let name = name.trim().to_lowercase();
        !name.is_empty()
            && !self
                .decks
                .keys()
                .any(|existing| existing.trim().to_lowercase() == name)
    }

    /// The scenes `inventory` reports, in display order, with the curation
    /// Program needs to assign deck slots.
    pub(crate) fn deck_view(&self, inventory: &SceneInventory) -> SceneDeckView {
        let reported = inventory.scenes.iter().map(|scene| scene.id.as_str());
        let scenes = self
            .ordered_scene_ids(reported)
            .into_iter()
            .map(|name| {
                let entry = self.scenes.get(&name);
                DeckScene {
                    role: entry.and_then(|entry| entry.role),
                    favorite: entry.is_some_and(|entry| entry.favorite),
                    matches_filter: self.scene_filter.matches(&name, entry),
                    name: name.into(),
                }
            })
            .collect();
        SceneDeckView::new(scenes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::program::role::SceneRole;
    use crate::domain::program::scene::Scene;

    #[test]
    fn ambiguous_or_empty_imported_deck_names_are_rejected() {
        for raw in [
            r#"{"decks":{"":{}}}"#,
            r#"{"decks":{"Podcast":{}," podcast ":{}}}"#,
        ] {
            assert!(serde_json::from_str::<SceneRegistry>(raw).is_err());
        }
        let registry: SceneRegistry =
            serde_json::from_str(r#"{"decks":{" Podcast ":{}}}"#).unwrap();
        assert!(!registry.can_save_deck("podcast"));
    }

    #[test]
    fn saved_decks_reject_ambiguous_names_and_round_trip_without_changing_current_view() {
        let mut registry = SceneRegistry::default();
        let filter = SceneFilter {
            query: "interview guest".into(),
            favorites_only: true,
        };
        assert!(!registry.save_deck("  ", filter.clone()));
        assert!(registry.save_deck(" Podcast ", filter.clone()));
        assert!(!registry.save_deck("PODCAST", SceneFilter::default()));
        assert_eq!(registry.scene_filter, SceneFilter::default());
        assert_eq!(registry.decks["Podcast"], filter);
        let raw = serde_saphyr::to_string(&registry).unwrap();
        let restored: SceneRegistry = serde_saphyr::from_str(&raw).unwrap();
        assert_eq!(restored, registry);
        let legacy: SceneRegistry = serde_json::from_str("{}").unwrap();
        assert!(legacy.decks.is_empty());
        assert!(!legacy.scene_filter.is_active());
    }

    #[test]
    fn setting_the_scene_filter_reports_only_real_changes() {
        let mut registry = SceneRegistry::default();
        let filter = SceneFilter {
            query: "guest".into(),
            favorites_only: true,
        };
        assert!(!registry.set_scene_filter(SceneFilter::default()));
        assert!(registry.set_scene_filter(filter.clone()));
        assert!(!registry.set_scene_filter(filter.clone()));
        assert_eq!(registry.scene_filter, filter);
    }

    #[test]
    fn filter_matches_names_and_tags_without_mutating_order_or_metadata() {
        let mut registry = SceneRegistry::default();
        registry.set_scene_tags("Guest Camera", ["Interview".into(), "Київ".into()]);
        registry.set_scene_favorite("Guest Camera", true);
        registry.scene_order = vec!["Intro".into(), "Guest Camera".into()];
        registry.scene_filter = SceneFilter {
            query: "  guest ІНТЕРVIEW  ".into(),
            favorites_only: false,
        };
        assert!(!registry.scene_matches_filter("Guest Camera"));
        registry.scene_filter.query = "GUEST Київ".into();
        assert!(registry.scene_matches_filter("Guest Camera"));
        assert!(!registry.scene_matches_filter("Intro"));
        registry.scene_filter = SceneFilter {
            query: String::new(),
            favorites_only: true,
        };
        assert!(registry.scene_matches_filter("Guest Camera"));
        assert!(!registry.scene_matches_filter("Intro"));
        registry.scene_filter = SceneFilter::default();
        assert!(registry.scene_matches_filter("Intro"));
        assert_eq!(registry.scene_order, ["Intro", "Guest Camera"]);
        assert_eq!(registry.scenes["Guest Camera"].tags, ["Interview", "Київ"]);
    }

    fn inventory(names: &[&str]) -> SceneInventory {
        SceneInventory {
            scenes: names
                .iter()
                .map(|name| Scene {
                    id: (*name).into(),
                    uuid: None,
                })
                .collect(),
            ..SceneInventory::default()
        }
    }

    fn deck_scene(name: &str) -> DeckScene {
        DeckScene {
            name: name.into(),
            role: None,
            favorite: false,
            matches_filter: true,
        }
    }

    #[test]
    fn deck_view_lists_the_saved_order_then_unsaved_scenes_in_obs_order() {
        let registry = SceneRegistry {
            scene_order: vec!["Break".into(), "Gone".into(), "Camera".into()],
            ..SceneRegistry::default()
        };

        assert_eq!(
            registry.deck_view(&inventory(&["Camera", "Slides", "Break"])),
            SceneDeckView::new(vec![
                deck_scene("Break"),
                deck_scene("Camera"),
                deck_scene("Slides"),
            ])
        );
    }

    #[test]
    fn deck_view_carries_each_scene_role_favorite_and_filter_match() {
        let mut registry = SceneRegistry::default();
        registry.set_scene_role("Camera", Some(SceneRole::Primary));
        registry.set_scene_role("Overlay", Some(SceneRole::Module));
        registry.set_scene_favorite("Slides", true);
        registry.scene_filter.query = "slides".into();

        assert_eq!(
            registry.deck_view(&inventory(&["Camera", "Overlay", "Slides", "New"])),
            SceneDeckView::new(vec![
                DeckScene {
                    role: Some(SceneRole::Primary),
                    matches_filter: false,
                    ..deck_scene("Camera")
                },
                DeckScene {
                    role: Some(SceneRole::Module),
                    matches_filter: false,
                    ..deck_scene("Overlay")
                },
                DeckScene {
                    favorite: true,
                    ..deck_scene("Slides")
                },
                DeckScene {
                    matches_filter: false,
                    ..deck_scene("New")
                },
            ])
        );
    }
}

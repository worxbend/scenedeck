//! Show curation storage: in-memory edits, the legacy registry file, and the
//! serde form those files share.
//!
//! Curation covers per-scene roles, tags, favorites, protection, accent colors
//! and icons; scene order and retained scenes; the scene view and its decks;
//! action bindings and Live pins; audio rules, presets and input icons; and
//! the graph validation rules.
//!
//! [`SceneRegistry`] is also the in-memory curation `AppState` edits; splitting
//! that from a domain aggregate is planned (ADR 0001).

mod decks;
mod dto;
mod file;
mod identity;
mod import;
mod rules;

pub(crate) use decks::SceneFilter;
pub(crate) use dto::SceneRenameResult;
pub use dto::{RuleConfig, SceneEntry, SceneRegistry};
// The input entry stays on this path so callers do not reach into `dto`.
#[allow(unused_imports)]
pub use dto::InputEntry;
pub use file::{
    read_registry, read_registry_from_path, read_registry_yaml_from_path, write_registry_to_path,
    write_registry_yaml_to_path,
};
pub(crate) use identity::RetainedScene;

use std::collections::HashMap;

use crate::domain::curation::show_curation::{SceneMetadata, SceneRegistrySnapshot};
use crate::domain::program::role::SceneRole;

/// Schema version of `registry.json`. A file from before the field existed
/// has no `version` and reads as this version.
const REGISTRY_FILE_VERSION: u32 = 1;

impl SceneRegistry {
    /// Follow an observed OBS rename without replacing another scene's metadata.
    /// Repeated delivery is harmless; the old card's position survives even if
    /// the destination name has a stale order entry.
    pub(crate) fn rename_scene(
        &mut self,
        old: &str,
        new: &str,
        uuid: Option<&str>,
    ) -> SceneRenameResult {
        if old == new || old.is_empty() || new.is_empty() {
            return SceneRenameResult::Unchanged;
        }
        if uuid.is_some_and(|uuid| self.scene_uuids.get(old).is_some_and(|known| known != uuid)) {
            return SceneRenameResult::Unchanged;
        }
        if self.scenes.contains_key(old) && self.scenes.contains_key(new) {
            return SceneRenameResult::Conflict;
        }
        let identity = self.scene_uuids.remove(old);
        let metadata = self.scenes.remove(old);
        let ordered = self.scene_order.iter().any(|name| name == old);
        let changed = metadata.is_some() || ordered || identity.is_some();
        if changed {
            if let Some(uuid) = uuid.map(str::to_owned).or(identity) {
                self.scene_uuids.insert(new.to_owned(), uuid);
            }
        }
        if let Some(metadata) = metadata {
            self.scenes.insert(new.to_owned(), metadata);
        }
        if ordered {
            self.scene_order.retain(|name| name != new);
            for name in &mut self.scene_order {
                if name == old {
                    *name = new.to_owned();
                }
            }
            self.set_scene_order(self.scene_order.clone());
        }
        if changed {
            SceneRenameResult::Renamed
        } else {
            SceneRenameResult::Unchanged
        }
    }

    /// Return known scene IDs in persisted order, appending IDs not yet stored.
    pub fn ordered_scene_ids<'a>(
        &self,
        scene_ids: impl IntoIterator<Item = &'a str>,
    ) -> Vec<String> {
        let available: Vec<&str> = scene_ids.into_iter().collect();
        let available_set: std::collections::HashSet<&str> = available.iter().copied().collect();
        let mut seen = std::collections::HashSet::new();
        let mut ordered = Vec::with_capacity(available.len());

        for scene_id in &self.scene_order {
            if available_set.contains(scene_id.as_str()) && seen.insert(scene_id.as_str()) {
                ordered.push(scene_id.clone());
            }
        }
        for scene_id in available {
            if seen.insert(scene_id) {
                ordered.push(scene_id.to_string());
            }
        }
        ordered
    }

    /// Replace the persisted display order after removing duplicate IDs.
    pub fn set_scene_order(&mut self, scene_ids: impl IntoIterator<Item = String>) -> bool {
        let mut seen = std::collections::HashSet::new();
        let order: Vec<String> = scene_ids
            .into_iter()
            .filter(|scene_id| seen.insert(scene_id.clone()))
            .collect();
        if self.scene_order == order {
            return false;
        }
        self.scene_order = order;
        true
    }

    /// Convert serialized registry data into a domain-facing immutable snapshot.
    pub fn snapshot(&self) -> SceneRegistrySnapshot {
        let scenes = self
            .scenes
            .iter()
            .filter_map(|(scene_id, entry)| {
                let role = entry.role?;
                Some((
                    scene_id.clone().into(),
                    SceneMetadata {
                        role,
                        tags: entry.tags.clone(),
                        protected: entry.protected,
                    },
                ))
            })
            .collect();

        SceneRegistrySnapshot::new(scenes, self.rules.policy())
    }

    /// Set or clear the role for one scene while preserving existing metadata.
    ///
    /// Assigning a role creates default metadata when the scene is not already
    /// registered. Passing `None` removes the scene entry entirely. Returns
    /// `true` when the registry changed.
    pub fn set_scene_role(&mut self, scene_id: &str, role: Option<SceneRole>) -> bool {
        upsert_entry(
            &mut self.scenes,
            scene_id,
            |entry| entry.role = role,
            SceneEntry::is_empty,
        )
    }
}

impl SceneRegistry {
    /// Set or clear one scene's icon, preserving the rest of its metadata.
    ///
    /// Returns `true` when the registry changed. Clearing the last piece of
    /// metadata removes the entry, so an untouched scene leaves no trace.
    pub fn set_scene_icon(&mut self, scene_id: &str, icon: Option<&str>) -> bool {
        let icon = icon.map(str::to_string);
        upsert_entry(
            &mut self.scenes,
            scene_id,
            |entry| entry.icon = icon,
            SceneEntry::is_empty,
        )
    }

    /// Set or clear one audio input's icon.
    pub fn set_input_icon(&mut self, input_id: &str, icon: Option<&str>) -> bool {
        let icon = icon.map(str::to_string);
        upsert_entry(
            &mut self.inputs,
            input_id,
            |entry| entry.icon = icon,
            |entry| entry.icon.is_none(),
        )
    }

    /// Icon key assigned to a scene, if it has one.
    pub fn scene_icon(&self, scene_id: &str) -> Option<&str> {
        self.scenes.get(scene_id)?.icon.as_deref()
    }

    /// Icon key assigned to an audio input, if it has one.
    pub fn input_icon(&self, input_id: &str) -> Option<&str> {
        self.inputs.get(input_id)?.icon.as_deref()
    }
}

impl SceneRegistry {
    /// Trim tags and keep the first spelling of each case-insensitive label.
    /// Clearing tags preserves every other scene field.
    pub(crate) fn set_scene_tags(
        &mut self,
        scene: &str,
        tags: impl IntoIterator<Item = String>,
    ) -> bool {
        let mut seen = std::collections::HashSet::new();
        let tags: Vec<_> = tags
            .into_iter()
            .map(|tag| tag.trim().to_owned())
            .filter(|tag| !tag.is_empty() && seen.insert(tag.to_lowercase()))
            .collect();
        upsert_entry(
            &mut self.scenes,
            scene,
            |entry| entry.tags = tags,
            SceneEntry::is_empty,
        )
    }

    /// Mark or unmark a scene without removing its other curation.
    pub(crate) fn set_scene_favorite(&mut self, scene: &str, favorite: bool) -> bool {
        upsert_entry(
            &mut self.scenes,
            scene,
            |entry| entry.favorite = favorite,
            SceneEntry::is_empty,
        )
    }
}

impl SceneRegistry {
    /// Set or clear one scene's accent colour, preserving the rest of its
    /// metadata.
    ///
    /// Shaped exactly like [`SceneRegistry::set_scene_icon`], and for the same
    /// reason: which fields make an entry worth keeping is a registry rule, not
    /// something a page should decide while handling a colour-picker signal.
    ///
    /// Returns `true` when the registry changed.
    pub fn set_scene_accent(&mut self, scene_id: &str, accent_color: Option<String>) -> bool {
        // Clearing an accent on a scene with no entry changes nothing,
        // and must not create one.
        upsert_entry(
            &mut self.scenes,
            scene_id,
            |entry| entry.accent_color = accent_color,
            SceneEntry::is_empty,
        )
    }
}

/// Edit the entry for `key`, or insert one when the edit is worth keeping.
///
/// No stored entry and an empty result is not a change, so clearing a scene
/// that was never stored does not create one. An existing entry that the edit
/// empties is removed. `prune_if_empty` is that emptiness rule.
fn upsert_entry<V>(
    map: &mut HashMap<String, V>,
    key: &str,
    edit: impl FnOnce(&mut V),
    prune_if_empty: impl Fn(&V) -> bool,
) -> bool
where
    V: Default + Clone + PartialEq,
{
    let Some(entry) = map.get_mut(key) else {
        let mut created = V::default();
        edit(&mut created);
        if prune_if_empty(&created) {
            return false;
        }
        map.insert(key.to_owned(), created);
        return true;
    };
    let before = entry.clone();
    edit(entry);
    if *entry == before {
        return false;
    }
    let remove = prune_if_empty(entry);
    if remove {
        map.remove(key);
    }
    true
}

/// Normalize a GTK color selection to the persisted `#RRGGBB` form.
pub fn scene_accent_hex(red: f32, green: f32, blue: f32) -> String {
    fn channel(value: f32) -> u8 {
        (value.clamp(0.0, 1.0) * 255.0).round() as u8
    }
    format!(
        "#{:02X}{:02X}{:02X}",
        channel(red),
        channel(green),
        channel(blue)
    )
}

/// Parse persisted scene accents. Invalid hand-edited values are ignored.
pub fn parse_scene_accent(value: &str) -> Option<(u8, u8, u8)> {
    let hex = value.strip_prefix('#').unwrap_or(value);
    if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    Some((
        u8::from_str_radix(&hex[0..2], 16).ok()?,
        u8::from_str_radix(&hex[2..4], 16).ok()?,
        u8::from_str_radix(&hex[4..6], 16).ok()?,
    ))
}

#[cfg(test)]
mod tests;

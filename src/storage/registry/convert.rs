//! Domain conversion for show curation.
//!
//! The file reader and writer stay on [`SceneRegistry`](super::SceneRegistry).
//! This conversion is not on that path. A hand-edited accent or a repeated
//! order line still loads, and the bytes on disk stay the DTO's.
//!
//! [`From`] rebuilds scene curation only. Bindings, pins, audio alerts and
//! presets belong to other contexts, so they stay empty. Writing the file
//! still serializes the DTO the caller already holds.

use std::collections::HashMap;

use crate::domain::curation::show_curation::{
    CurationDefect, CurationRules, InputIcon, RetainedCuration, RetainedDraft, SceneCuration,
    SceneCurationParts, SceneDraft, SceneView, ShowCuration, ShowCurationParts,
};

use super::{InputEntry, RetainedScene, RuleConfig, SceneEntry, SceneFilter, SceneRegistryDto};

impl TryFrom<SceneRegistryDto> for ShowCuration {
    type Error = CurationDefect;

    fn try_from(dto: SceneRegistryDto) -> Result<Self, Self::Error> {
        ShowCuration::try_new(parts_from(&dto))
    }
}

impl From<&ShowCuration> for SceneRegistryDto {
    fn from(curation: &ShowCuration) -> Self {
        let (scenes, scene_uuids) = scenes_and_uuids(curation);
        let rules = curation.rules();
        Self {
            scenes,
            scene_uuids,
            retained_scenes: curation.retained().iter().map(retained_scene).collect(),
            scene_order: curation.order().to_vec(),
            scene_filter: scene_filter(curation.view()),
            decks: curation
                .decks()
                .iter()
                .map(|(name, view)| (name.clone(), scene_filter(view)))
                .collect(),
            inputs: curation
                .inputs()
                .iter()
                .map(|(name, icon)| {
                    (
                        name.clone(),
                        InputEntry {
                            icon: icon.icon.clone(),
                        },
                    )
                })
                .collect(),
            rules: RuleConfig {
                primary_can_depend_on: rules.primary_can_depend_on.clone(),
                module_can_depend_on: rules.module_can_depend_on.clone(),
                forbidden_edges: rules.forbidden_edges.clone(),
            },
            // Bindings, pins, alerts and presets belong to other contexts.
            action_bindings: Default::default(),
            quick_actions: Default::default(),
            audio_alerts: Default::default(),
            audio_presets: Default::default(),
        }
    }
}

fn parts_from(dto: &SceneRegistryDto) -> ShowCurationParts {
    ShowCurationParts {
        scenes: scene_drafts(dto),
        order: dto.scene_order.clone(),
        rules: rules_from(&dto.rules),
        retained: dto.retained_scenes.iter().map(retained_draft).collect(),
        view: view_from(&dto.scene_filter),
        decks: dto
            .decks
            .iter()
            .map(|(name, filter)| (name.clone(), view_from(filter)))
            .collect(),
        inputs: dto
            .inputs
            .iter()
            .map(|(name, entry)| {
                (
                    name.clone(),
                    InputIcon {
                        icon: entry.icon.clone(),
                    },
                )
            })
            .collect(),
    }
}

fn scene_drafts(dto: &SceneRegistryDto) -> Vec<SceneDraft> {
    let mut names: Vec<&str> = dto
        .scenes
        .keys()
        .map(String::as_str)
        .chain(dto.scene_uuids.keys().map(String::as_str))
        .collect();
    names.sort_unstable();
    names.dedup();
    names
        .into_iter()
        .map(|name| SceneDraft {
            uuid_text: dto.scene_uuids.get(name).cloned(),
            curation: dto.scenes.get(name).map(scene_parts),
            name: name.to_owned(),
        })
        .collect()
}

fn scene_parts(entry: &SceneEntry) -> SceneCurationParts {
    SceneCurationParts {
        role: entry.role,
        tags: entry.tags.clone(),
        favorite: entry.favorite,
        protected: entry.protected,
        accent: entry.accent_color.clone(),
        icon: entry.icon.clone(),
    }
}

fn rules_from(rules: &RuleConfig) -> CurationRules {
    CurationRules {
        primary_can_depend_on: rules.primary_can_depend_on.clone(),
        module_can_depend_on: rules.module_can_depend_on.clone(),
        forbidden_edges: rules.forbidden_edges.clone(),
    }
}

fn view_from(filter: &SceneFilter) -> SceneView {
    SceneView {
        query: filter.query.clone(),
        favorites_only: filter.favorites_only,
    }
}

fn retained_draft(scene: &RetainedScene) -> RetainedDraft {
    RetainedDraft {
        name: scene.name.clone(),
        uuid: scene.uuid.clone(),
        entry: scene.entry.as_ref().map(scene_parts),
        order: scene.order,
    }
}

fn scenes_and_uuids(
    curation: &ShowCuration,
) -> (HashMap<String, SceneEntry>, HashMap<String, String>) {
    let mut scenes = HashMap::new();
    let mut scene_uuids = HashMap::new();
    for (scene, stored) in curation.scenes() {
        if let Some(text) = stored.uuid_text() {
            scene_uuids.insert(scene.name.clone(), text.to_owned());
        }
        if let Some(entry) = stored.curation() {
            scenes.insert(scene.name.clone(), scene_entry(entry));
        }
    }
    (scenes, scene_uuids)
}

fn scene_entry(curation: &SceneCuration) -> SceneEntry {
    SceneEntry {
        role: curation.role(),
        tags: curation.tags().to_vec(),
        favorite: curation.favorite(),
        protected: curation.protected(),
        accent_color: curation.accent().map(str::to_owned),
        icon: curation.icon().map(str::to_owned),
    }
}

fn scene_filter(view: &SceneView) -> SceneFilter {
    SceneFilter {
        query: view.query.clone(),
        favorites_only: view.favorites_only,
    }
}

fn retained_scene(retained: &RetainedCuration) -> RetainedScene {
    RetainedScene {
        name: retained.name.clone(),
        uuid: retained.uuid.clone(),
        entry: retained.entry.as_ref().map(scene_entry),
        order: retained.order,
    }
}

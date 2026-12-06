//! The domain snapshot and the golden wire fixtures.

use super::scratch_file;
use crate::domain::curation::show_curation::{
    CurationDefect, SceneDraft, ShowCuration, ShowCurationParts,
};
use crate::domain::kernel::identity::{ObsUuid, SceneRef};
use crate::domain::program::graph::EdgeStatus;
use crate::domain::program::policy::{GraphDependencyPolicy, RoleDependency};
use crate::storage::registry::*;

#[test]
fn registry_snapshot_converts_string_rules_to_typed_policy() {
    let mut registry = SceneRegistry::default();
    registry
        .rules
        .primary_can_depend_on
        .push("module".to_string());
    registry
        .rules
        .forbidden_edges
        .push(["primary".to_string(), "debug".to_string()]);

    let snapshot = registry.snapshot();

    assert_eq!(
        snapshot.graph_policy().primary_can_depend_on(),
        &[SceneRole::Module]
    );
    assert!(snapshot
        .graph_policy()
        .forbidden_edges()
        .contains(&RoleDependency::new(SceneRole::Primary, SceneRole::Debug)));
    assert_eq!(
        snapshot
            .graph_policy()
            .classify(Some(SceneRole::Raw), Some(SceneRole::Module)),
        EdgeStatus::Forbidden
    );
}

#[test]
fn registry_json_fixture_round_trips_through_the_file_writer() {
    let fixture = include_str!("../../fixtures/registry.json");
    let (_dir, path) = scratch_file("registry-golden", "json");
    let registry: SceneRegistry = serde_json::from_str(fixture).unwrap();

    write_registry_to_path(&path, &registry).unwrap();

    let written: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let original: serde_json::Value = serde_json::from_str(fixture).unwrap();
    assert_eq!(written, original);
}

#[test]
fn registry_yaml_fixture_round_trips() {
    // Not `read_registry_yaml_from_path`: that import clears identities.
    crate::storage::golden::yaml_round_trip::<SceneRegistry>(include_str!(
        "../../fixtures/registry.yaml"
    ));
}

#[test]
fn registry_fixture_names_every_collection_field() {
    let names = collection_serde_names();
    for anchor in ["scenes", "decks", "audio_presets"] {
        assert!(
            names.iter().any(|name| name == anchor),
            "{anchor} not seen as a collection; got {names:?}"
        );
    }
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("../../fixtures/registry.json")).unwrap();
    let object = fixture.as_object().unwrap();
    let missing: Vec<_> = names
        .iter()
        .filter(|name| !object.contains_key(name.as_str()))
        .cloned()
        .collect();
    assert!(
        missing.is_empty(),
        "registry fixture is missing collection fields {missing:?}"
    );
}

fn collection_serde_names() -> Vec<String> {
    let file = syn::parse_file(include_str!("../dto.rs")).unwrap();
    let fields = file
        .items
        .into_iter()
        .find_map(|item| {
            let syn::Item::Struct(item) = item else {
                return None;
            };
            (item.ident == "SceneRegistry").then_some(item.fields)
        })
        .unwrap();
    let syn::Fields::Named(fields) = fields else {
        panic!("SceneRegistry fields are named");
    };
    let mut names: Vec<String> = fields
        .named
        .into_iter()
        .filter(|field| is_collection(&field.ty))
        .map(|field| {
            serde_name(&field).unwrap_or_else(|| field.ident.expect("named field").to_string())
        })
        .collect();
    names.sort();
    names
}

fn is_collection(ty: &syn::Type) -> bool {
    // shortcut: direct Vec/HashMap/BTreeMap plus PresetLibrary, upgrade when another named collection appears
    let syn::Type::Path(path) = ty else {
        return false;
    };
    matches!(
        path.path
            .segments
            .last()
            .map(|segment| segment.ident.to_string())
            .as_deref(),
        Some("Vec" | "HashMap" | "BTreeMap" | "PresetLibrary")
    )
}

#[test]
fn fixture_scene_fields_round_trip_through_show_curation() {
    let fixture = include_str!("../../fixtures/registry.json");
    let dto: SceneRegistryDto = serde_json::from_str(fixture).unwrap();
    assert!(!dto.action_bindings.is_empty());
    assert!(!dto.quick_actions.is_empty());
    assert!(!dto.audio_alerts.is_empty());
    assert!(!dto.audio_presets.is_empty());

    let curation = ShowCuration::try_from(dto.clone()).unwrap();
    let intro = SceneRef {
        name: "Intro".to_owned(),
        uuid: ObsUuid::parse("scene-1"),
    };
    let stored = curation.scene(&intro).unwrap();
    assert_eq!(stored.uuid_text(), Some("scene-1"));
    assert_eq!(stored.curation().unwrap().accent(), Some("#336699"));

    let bare = SceneRegistryDto::from(&curation);
    assert!(bare.action_bindings.is_empty());
    assert!(bare.quick_actions.is_empty());
    assert!(bare.audio_alerts.is_empty());
    assert!(bare.audio_presets.is_empty());

    let mut restored = bare;
    restored.action_bindings = dto.action_bindings.clone();
    restored.quick_actions = dto.quick_actions.clone();
    restored.audio_alerts = dto.audio_alerts.clone();
    restored.audio_presets = dto.audio_presets.clone();
    assert_eq!(restored, dto);
}

#[test]
fn duplicate_scene_order_is_rejected() {
    let dto = SceneRegistry {
        scene_order: vec!["Intro".to_owned(), "Intro".to_owned()],
        ..SceneRegistry::default()
    };

    let error = ShowCuration::try_from(dto).unwrap_err();

    assert_eq!(
        error,
        CurationDefect::DuplicateOrder {
            scene: "Intro".to_owned()
        }
    );
}

#[test]
fn unparsable_accent_is_rejected() {
    let mut dto = SceneRegistry::default();
    dto.scenes.insert(
        "Intro".to_owned(),
        SceneEntry {
            accent_color: Some("red".to_owned()),
            ..SceneEntry::default()
        },
    );

    let error = ShowCuration::try_from(dto).unwrap_err();

    assert_eq!(
        error,
        CurationDefect::Accent {
            scene: "Intro".to_owned(),
            value: "red".to_owned()
        }
    );
}

#[test]
fn unknown_rule_keys_round_trip_and_stay_out_of_the_policy() {
    let dto = SceneRegistry {
        rules: RuleConfig {
            primary_can_depend_on: vec!["module".to_owned(), "not-a-role".to_owned()],
            forbidden_edges: vec![["nope".to_owned(), "debug".to_owned()]],
            ..RuleConfig::default()
        },
        ..SceneRegistry::default()
    };

    let curation = ShowCuration::try_from(dto.clone()).unwrap();
    let restored = SceneRegistryDto::from(&curation);
    assert_eq!(restored.rules, dto.rules);

    let policy = curation.policy();
    assert_eq!(policy.primary_can_depend_on(), &[SceneRole::Module]);
    assert_eq!(
        policy.forbidden_edges(),
        GraphDependencyPolicy::default().forbidden_edges()
    );
}

#[test]
fn nil_and_empty_uuid_text_round_trips() {
    let mut dto = SceneRegistry::default();
    dto.scene_uuids.insert(
        "Intro".to_owned(),
        "00000000-0000-0000-0000-000000000000".to_owned(),
    );
    dto.scene_uuids.insert("Blank".to_owned(), String::new());
    dto.scenes.insert("Intro".to_owned(), SceneEntry::default());

    let curation = ShowCuration::try_from(dto.clone()).unwrap();
    let intro = SceneRef {
        name: "Intro".to_owned(),
        uuid: None,
    };
    assert_eq!(
        curation.scene(&intro).unwrap().uuid_text(),
        Some("00000000-0000-0000-0000-000000000000")
    );
    let blank = SceneRef {
        name: "Blank".to_owned(),
        uuid: None,
    };
    assert_eq!(curation.scene(&blank).unwrap().uuid_text(), Some(""));

    let restored = SceneRegistryDto::from(&curation);
    assert_eq!(restored.scene_uuids, dto.scene_uuids);
    assert_eq!(restored.scenes, dto.scenes);
}

#[test]
fn two_entries_with_one_name_are_rejected() {
    let parts = ShowCurationParts {
        scenes: vec![
            SceneDraft {
                name: "Intro".to_owned(),
                uuid_text: Some("scene-a".to_owned()),
                curation: None,
            },
            SceneDraft {
                name: "Intro".to_owned(),
                uuid_text: Some("scene-b".to_owned()),
                curation: None,
            },
        ],
        ..ShowCurationParts::default()
    };

    let error = ShowCuration::try_new(parts).unwrap_err();

    assert_eq!(
        error,
        CurationDefect::DuplicateScene {
            scene: "Intro".to_owned()
        }
    );
}

#[test]
fn an_empty_scene_name_is_kept() {
    let mut dto = SceneRegistry::default();
    dto.scenes.insert(String::new(), SceneEntry::default());

    let curation = ShowCuration::try_from(dto).unwrap();

    let scene = SceneRef {
        name: String::new(),
        uuid: None,
    };
    assert!(curation.scene(&scene).is_some());
}

fn serde_name(field: &syn::Field) -> Option<String> {
    let mut renamed = None;
    for attr in &field.attrs {
        if !attr.path().is_ident("serde") {
            continue;
        }
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("rename") {
                let value = meta.value()?;
                let literal: syn::LitStr = value.parse()?;
                renamed = Some(literal.value());
            } else if meta.input.peek(syn::Token![=]) {
                let value = meta.value()?;
                let _: syn::Expr = value.parse()?;
            }
            Ok(())
        })
        .expect("serde attribute parses");
    }
    renamed
}

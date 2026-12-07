use std::io;
use std::path::{Path, PathBuf};

use super::file::{read_store, write_store};
use super::store::{validate, ShowWorkspaceStore, StoredWorkspace, WorkspaceStore};
use super::*;
use crate::storage::registry::{read_registry_from_path, SceneRegistry};

const NOW: u64 = 1_000;

#[test]
fn decks_and_current_filters_remain_separate_after_reloading_workspaces() {
    use crate::storage::registry::SceneFilter;
    let (dir, first) = fixture();
    let shows = ShowWorkspaceStore::new();
    let mut registry = first.load_or_create(None, &shows, NOW).unwrap().curation;
    registry.scene_filter = SceneFilter {
        query: "podcast".into(),
        favorites_only: true,
    };
    registry.save_deck("Show", registry.scene_filter.clone());
    registry.action_bindings.insert_stored(
        crate::domain::workspace::action_shortcut::ActionBinding {
            shortcut: crate::domain::workspace::action_shortcut::ActionShortcut {
                key: "F8".into(),
                modifiers: crate::domain::kernel::keystroke::Modifiers::NONE,
            },
            action: crate::domain::workspace::operator_action::OperatorAction::SaveReplay,
            enabled: true,
        },
    );
    registry
        .quick_actions
        .push(crate::domain::workspace::operator_action::OperatorPin {
            action: crate::domain::workspace::operator_action::OperatorAction::SaveReplay,
            enabled: true,
        });
    registry
        .audio_alerts
        .push(crate::domain::diagnostics::health::audio_rule::AudioRule {
            target: crate::domain::kernel::identity::ActionTarget {
                name: "Mic".into(),
                uuid: crate::domain::kernel::identity::ObsUuid::parse("mic-one"),
            },
            enabled: true,
            silence: true,
            clipping: false,
        });
    first.write(&registry, &shows, NOW).unwrap();
    let CurationTarget::ShowWorkspace { path, mut key } = first.clone() else {
        unreachable!()
    };
    key.connection = "another OBS".into();
    let second = CurationTarget::ShowWorkspace { path, key };
    let mut other = second.load_or_create(None, &shows, NOW).unwrap().curation;
    assert!(other.decks.is_empty());
    assert!(other.action_bindings.is_empty());
    assert!(other.quick_actions.is_empty());
    assert!(other.audio_alerts.is_empty());
    other.scene_filter.query = "game".into();
    other.save_deck("Show", other.scene_filter.clone());
    second.write(&other, &shows, NOW).unwrap();
    assert_eq!(first.read().unwrap(), registry);
    assert_eq!(second.read().unwrap(), other);
    std::fs::remove_dir_all(dir).unwrap();
}

fn fixture() -> (PathBuf, CurationTarget) {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!(
        "scenedeck-workspaces-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let mut target = CurationTarget::workspace(WorkspaceKey {
        connection: "default".into(),
        endpoint: "obs:4455".into(),
        collection: "Podcast".into(),
    });
    if let CurationTarget::ShowWorkspace { path, .. } = &mut target {
        *path = dir.join("shows.json");
    }
    (dir, target)
}

#[test]
fn migration_is_once_and_collection_writes_preserve_other_workspaces() {
    let (dir, podcast) = fixture();
    let shows = ShowWorkspaceStore::new();
    let legacy = dir.join("registry.json");
    let mut registry = SceneRegistry::default();
    registry.set_scene_icon("Camera", Some("podcast"));
    let mut source = CurationTarget::legacy();
    if let CurationTarget::LegacyRegistry(path) = &mut source {
        *path = legacy.clone();
    }
    source.write(&registry, &shows, NOW).unwrap();
    assert_eq!(
        podcast
            .load_or_create(Some(&legacy), &shows, NOW)
            .unwrap()
            .curation
            .scene_icon("Camera"),
        Some("podcast")
    );
    let CurationTarget::ShowWorkspace { path, mut key } = podcast.clone() else {
        unreachable!()
    };
    key.collection = "Gaming".into();
    let gaming = CurationTarget::ShowWorkspace { path, key };
    assert!(gaming
        .load_or_create(Some(&legacy), &shows, NOW)
        .unwrap()
        .curation
        .scenes
        .is_empty());
    registry.set_scene_icon("Camera", Some("gaming"));
    gaming.write(&registry, &shows, NOW).unwrap();
    assert_eq!(
        podcast.read().unwrap().scene_icon("Camera"),
        Some("podcast")
    );
    assert_eq!(gaming.read().unwrap().scene_icon("Camera"), Some("gaming"));
    assert_eq!(
        read_registry_from_path(&legacy)
            .unwrap()
            .scene_icon("Camera"),
        Some("podcast")
    );
    assert_eq!(
        podcast
            .load_or_create(Some(&legacy), &shows, NOW)
            .unwrap()
            .curation
            .scene_icon("Camera"),
        Some("podcast")
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn corrupt_legacy_or_future_store_never_becomes_an_empty_migration() {
    let (dir, target) = fixture();
    let shows = ShowWorkspaceStore::new();
    let legacy = dir.join("registry.json");
    std::fs::write(&legacy, "invalid legacy").unwrap();
    assert!(target.load_or_create(Some(&legacy), &shows, NOW).is_err());
    assert!(!dir.join("shows.json").exists());
    let future = r#"{"version":99,"entries":[]}"#;
    std::fs::write(dir.join("shows.json"), future).unwrap();
    assert!(target.load_or_create(None, &shows, NOW).is_err());
    assert!(target
        .write(&SceneRegistry::default(), &shows, NOW)
        .is_err());
    assert_eq!(
        std::fs::read_to_string(dir.join("shows.json")).unwrap(),
        future
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn workspace_store_transactions_are_busy_while_another_process_holds_its_lock() {
    let (dir, podcast) = fixture();
    let shows = ShowWorkspaceStore::new();
    podcast.load_or_create(None, &shows, NOW).unwrap();
    let path = dir.join("shows.json");
    let before = std::fs::read(&path).unwrap();
    let other_process = crate::storage::lock::lock_store(&path).unwrap();
    let mut changed = SceneRegistry::default();
    changed.set_scene_icon("Camera", Some("changed"));

    let write = podcast.write(&changed, &shows, NOW).unwrap_err();
    let create = workspace(&path, "Gaming")
        .load_or_create(None, &shows, NOW)
        .unwrap_err();
    let reopened = podcast.load_or_create(None, &shows, NOW).unwrap();

    assert!(write.is_busy());
    assert!(create.is_busy());
    assert!(reopened.evicted.is_empty());
    assert_eq!(std::fs::read(&path).unwrap(), before);
    drop(other_process);
    podcast.write(&changed, &shows, NOW).unwrap();
    std::fs::remove_dir_all(dir).unwrap();
}

fn workspace(path: &Path, collection: &str) -> CurationTarget {
    CurationTarget::ShowWorkspace {
        path: path.to_path_buf(),
        key: WorkspaceKey {
            connection: "default".into(),
            endpoint: "obs:4455".into(),
            collection: collection.into(),
        },
    }
}

fn key_of(target: &CurationTarget) -> WorkspaceKey {
    let CurationTarget::ShowWorkspace { key, .. } = target else {
        unreachable!()
    };
    key.clone()
}

/// A full store whose entry `n` was last used at `stamp(n)`.
fn full_store(path: &Path, stamp: impl Fn(u64) -> u64) -> WorkspaceStore {
    let entries = (0..MAX_WORKSPACES as u64)
        .map(|n| StoredWorkspace {
            key: key_of(&workspace(path, &format!("Show {n}"))),
            curation: SceneRegistry::default(),
            last_used_unix_ms: stamp(n),
        })
        .collect();
    WorkspaceStore {
        entries,
        ..WorkspaceStore::default()
    }
}

fn stored_keys(path: &Path) -> Vec<WorkspaceKey> {
    read_store(path)
        .unwrap()
        .entries
        .into_iter()
        .map(|entry| entry.key)
        .collect()
}

#[test]
fn creating_one_workspace_past_the_cap_evicts_only_the_least_recently_used() {
    let (dir, _) = fixture();
    let path = dir.join("shows.json");
    write_store(&path, &full_store(&path, |n| 100 + n)).unwrap();
    let shows = ShowWorkspaceStore::new();
    let created = workspace(&path, "New");

    let loaded = created.load_or_create(None, &shows, NOW).unwrap();

    assert_eq!(loaded.evicted, [key_of(&workspace(&path, "Show 0"))]);
    let keys = stored_keys(&path);
    assert_eq!(keys.len(), MAX_WORKSPACES);
    assert!(keys.contains(&key_of(&created)));
    assert!(keys.contains(&key_of(&workspace(&path, "Show 1"))));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn eviction_skips_the_legacy_owner_and_a_target_stamped_behind_a_skewed_clock() {
    let (dir, _) = fixture();
    let path = dir.join("shows.json");
    // Every entry was used "after" now, as if the clock moved backwards.
    let mut store = full_store(&path, |n| u64::MAX - 100 + n);
    store.legacy_owner = Some(key_of(&workspace(&path, "Show 0")));
    write_store(&path, &store).unwrap();
    let shows = ShowWorkspaceStore::new();
    let created = workspace(&path, "New");

    let loaded = created.load_or_create(None, &shows, NOW).unwrap();

    assert_eq!(loaded.evicted, [key_of(&workspace(&path, "Show 1"))]);
    let keys = stored_keys(&path);
    assert!(keys.contains(&key_of(&created)));
    assert!(keys.contains(&key_of(&workspace(&path, "Show 0"))));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn an_earlier_save_does_not_forget_a_later_last_used_stamp() {
    let (dir, _) = fixture();
    let path = dir.join("shows.json");
    let mut store = full_store(&path, |_| NOW + 50);
    store.entries[0].last_used_unix_ms = NOW + 100;
    write_store(&path, &store).unwrap();
    let shows = ShowWorkspaceStore::new();

    workspace(&path, "Show 0")
        .write(&SceneRegistry::default(), &shows, NOW)
        .unwrap();
    let loaded = workspace(&path, "New")
        .load_or_create(None, &shows, NOW)
        .unwrap();

    assert_eq!(loaded.evicted, [key_of(&workspace(&path, "Show 1"))]);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn reading_or_writing_a_workspace_protects_it_from_the_next_eviction() {
    let (dir, _) = fixture();
    let path = dir.join("shows.json");
    write_store(&path, &full_store(&path, |n| 100 + n)).unwrap();
    let shows = ShowWorkspaceStore::new();
    let read = workspace(&path, "Show 0");
    let written = workspace(&path, "Show 1");
    let before_read = std::fs::read(&path).unwrap();

    read.load_or_create(None, &shows, NOW).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), before_read);
    written
        .write(&SceneRegistry::default(), &shows, NOW)
        .unwrap();
    let loaded = workspace(&path, "New")
        .load_or_create(None, &shows, NOW)
        .unwrap();

    assert_eq!(loaded.evicted, [key_of(&workspace(&path, "Show 2"))]);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_read_does_not_protect_a_workspace_from_a_different_store() {
    let (dir, _) = fixture();
    let path = dir.join("shows.json");
    write_store(&path, &full_store(&path, |n| 100 + n)).unwrap();
    let seen = ShowWorkspaceStore::new();
    let other = ShowWorkspaceStore::new();

    workspace(&path, "Show 0")
        .load_or_create(None, &seen, NOW)
        .unwrap();
    workspace(&path, "Show 1")
        .write(&SceneRegistry::default(), &other, NOW)
        .unwrap();
    let loaded = workspace(&path, "New")
        .load_or_create(None, &other, NOW)
        .unwrap();

    assert_eq!(loaded.evicted, [key_of(&workspace(&path, "Show 0"))]);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn entries_saved_before_use_tracking_are_evicted_first_in_file_order() {
    let (dir, _) = fixture();
    let path = dir.join("shows.json");
    let mut store = full_store(&path, |n| 100 + n);
    store.entries[10].last_used_unix_ms = 0;
    store.entries[20].last_used_unix_ms = 0;
    let mut raw: serde_json::Value = serde_json::to_value(&store).unwrap();
    for index in [10, 20] {
        raw["entries"][index]
            .as_object_mut()
            .unwrap()
            .remove("last_used_unix_ms");
    }
    std::fs::write(&path, raw.to_string()).unwrap();
    let shows = ShowWorkspaceStore::new();

    let loaded = workspace(&path, "New")
        .load_or_create(None, &shows, NOW)
        .unwrap();

    assert_eq!(loaded.evicted, [key_of(&workspace(&path, "Show 10"))]);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn store_at_its_byte_limit_loads_and_one_byte_more_is_refused() {
    let (dir, target) = fixture();
    let path = dir.join("shows.json");
    let mut store = WorkspaceStore::default();
    store.entries.push(StoredWorkspace {
        key: key_of(&target),
        curation: SceneRegistry::default(),
        last_used_unix_ms: 1,
    });
    let mut raw = serde_json::to_vec(&store).unwrap();
    // JSON allows trailing whitespace: pad to exactly the store limit,
    // which is larger than one registry's limit.
    raw.resize(crate::storage::small_file::WORKSPACE_STORE_LIMIT, b' ');
    std::fs::write(&path, &raw).unwrap();

    assert_eq!(target.read().unwrap(), SceneRegistry::default());

    raw.push(b' ');
    std::fs::write(&path, &raw).unwrap();
    assert_eq!(
        target.read().unwrap_err().io_kind(),
        Some(io::ErrorKind::InvalidData)
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn show_workspace_fixture_round_trips() {
    let fixture = include_str!("../fixtures/show-workspaces.json");
    crate::storage::golden::json_round_trip::<WorkspaceStore>(fixture);
    validate(&serde_json::from_str(fixture).unwrap()).unwrap();
}

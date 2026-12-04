//! Startup reads of the config, and the repairs only startup performs.

use super::*;

#[test]
fn reading_an_unparsable_config_leaves_it_in_place_for_startup_to_move() {
    let dir = crate::storage::test_support::TempDir::new("config-unparsable-read");
    let path = dir.path().join("config.json");
    let original = r#"{ "obs": { "host": "192.168.1.42",, } }"#;
    std::fs::write(&path, original).unwrap();

    let loaded = read_config_from_path(&path);

    assert!(
        matches!(
            loaded.startup_notice,
            Some(ConfigStartupNotice::ParseFailed { backup: None, .. })
        ),
        "{:?}",
        loaded.startup_notice
    );
    assert_eq!(
        loaded.pending_repair,
        Some(PendingRepair::PreserveUnparsable)
    );
    assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
    assert!(!dir.path().join("config.json.invalid").exists());
}

#[test]
fn a_current_config_needs_no_startup_repair() {
    let loaded = read_config_from_path(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/storage/fixtures/config.json"),
    );

    assert_eq!(loaded.startup_notice, None);
    assert_eq!(loaded.pending_repair, None);
}

/// A downgrade meets a file from a newer build: an unknown field, and a
/// legacy stylesheet key that used to trigger a read-time rewrite.
const NEWER_CONFIG: &str = r#"{"version":999,"obs":{"host":"future.local","port":4455},"future_setting":{"preserve":true},"appearance":{"custom_css":{"enabled":true,"path":"/tmp/future.css"}}}"#;

#[test]
fn a_newer_config_stays_byte_identical_after_startup_and_a_settings_change() {
    let dir = crate::storage::test_support::TempDir::new("config-newer-save");
    let path = dir.path().join("config.json");
    std::fs::write(&path, NEWER_CONFIG).unwrap();

    let mut config = read_startup_config_from_path(&path).config;
    assert_eq!(std::fs::read_to_string(&path).unwrap(), NEWER_CONFIG);

    config.outputs.confirm_start_stream = true;
    let refused = write_config_to_path(&path, &config).unwrap_err();

    assert!(
        matches!(&refused, StorageError::Io(error) if error.kind() == io::ErrorKind::Unsupported),
        "{refused}"
    );
    assert_eq!(std::fs::read_to_string(&path).unwrap(), NEWER_CONFIG);
}

#[test]
fn a_newer_config_is_not_moved_aside_and_raises_the_newer_version_notice() {
    let dir = crate::storage::test_support::TempDir::new("config-newer-notice");
    let path = dir.path().join("config.json");
    std::fs::write(&path, NEWER_CONFIG).unwrap();

    let loaded = read_startup_config_from_path(&path);

    assert_eq!(
        loaded.startup_notice,
        Some(ConfigStartupNotice::NewerVersion { version: 999 })
    );
    assert_eq!(loaded.config.obs.host, "future.local");
    assert!(path.exists());
    assert!(!dir.path().join("config.json.invalid").exists());
}

#[test]
fn an_unparsable_newer_config_is_left_in_place_rather_than_moved_aside() {
    let dir = crate::storage::test_support::TempDir::new("config-newer-unparsable");
    let path = dir.path().join("config.json");
    let original = r#"{"version":999,"obs":{"port":"renamed in a newer build"}}"#;
    std::fs::write(&path, original).unwrap();

    let loaded = read_startup_config_from_path(&path);

    assert!(
        matches!(
            loaded.startup_notice,
            Some(ConfigStartupNotice::ParseFailed { backup: None, .. })
        ),
        "{:?}",
        loaded.startup_notice
    );
    assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
    assert!(!dir.path().join("config.json.invalid").exists());
}

#[test]
fn an_unparsable_config_is_kept_rather_than_overwritten() {
    // The scenario: a hand edit leaves a stray comma. The app starts on
    // defaults, and the very next save would land on this path — so the
    // original has to be somewhere else by then.
    let dir = std::env::temp_dir().join(format!(
        "scenedeck-config-invalid-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.json");
    let original = br#"{ "obs": { "host": "192.168.1.42",, } }"#;
    std::fs::write(&path, original).unwrap();

    let loaded = read_startup_config_from_path(&path);

    let backup = dir.join("config.json.invalid");
    assert!(backup.exists(), "the unparsable file was not preserved");
    assert_eq!(std::fs::read(&backup).unwrap(), original);
    assert!(
        !path.exists(),
        "the bad file was left where a save would hit it"
    );

    match loaded.startup_notice {
        Some(ConfigStartupNotice::ParseFailed {
            backup: Some(at), ..
        }) => {
            assert_eq!(at, backup);
        }
        other => panic!("expected a ParseFailed notice naming the backup, got {other:?}"),
    }
    // The app still starts, on defaults.
    assert_eq!(loaded.config.obs.host, "127.0.0.1");
    assert_eq!(loaded.pending_repair, None);

    std::fs::remove_dir_all(dir).unwrap();
}

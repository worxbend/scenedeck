use super::*;
use std::fs::create_dir_all;

/// A unique directory under the system temp dir for one test to work in.
fn temp_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "scenedeck-atomic-{}-{}-{}",
        tag,
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn atomic_files_and_new_directories_are_always_private() {
    use std::os::unix::fs::PermissionsExt;
    // A permissive umask proves the modes come from the writer.
    let isolated = crate::infra::isolated_test!();
    if !isolated.is_child() {
        isolated.umask(0o000).run_child();
        return;
    }
    let dir = temp_dir("private");
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o777)).unwrap();
    let path = dir.join("private.yaml");
    for mode in [0o600, 0o640] {
        std::fs::write(&path, b"old").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
        write(&path, b"new").unwrap();
        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    let new = dir.join("created/settings.json");
    write(&new, b"{}").unwrap();
    assert_eq!(
        std::fs::metadata(&new).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(
        std::fs::metadata(new.parent().unwrap())
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
    assert_eq!(
        std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777,
        0o777,
        "never chmod arbitrary export parents"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn failed_atomic_rename_keeps_original_and_cleans_temporary() {
    let dir = temp_dir("failure");
    let target = dir.join("target");
    std::fs::create_dir(&target).unwrap();
    assert!(write(&target, b"new").is_err());
    assert!(target.is_dir());
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn writes_the_contents_and_leaves_no_temporary_behind() {
    let dir = temp_dir("write");
    let path = dir.join("config.json");

    write(&path, b"{\"version\":3}").unwrap();

    assert_eq!(std::fs::read(&path).unwrap(), b"{\"version\":3}");
    let leftovers: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name())
        .filter(|name| name != "config.json")
        .collect();
    assert!(leftovers.is_empty(), "left behind {leftovers:?}");

    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn replaces_an_existing_file_whole() {
    let dir = temp_dir("replace");
    let path = dir.join("registry.json");
    std::fs::write(&path, b"an older and much longer set of contents").unwrap();

    write(&path, b"short").unwrap();

    // No tail of the previous contents survives, which is what makes the
    // result parseable rather than a blend of two versions.
    assert_eq!(std::fs::read(&path).unwrap(), b"short");

    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn creates_missing_parent_directories() {
    let dir = temp_dir("parents");
    let path = dir.join("nested").join("deeper").join("config.json");

    write(&path, b"{}").unwrap();

    assert!(path.exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_temporary_is_a_sibling_so_the_rename_stays_on_one_filesystem() {
    // A temporary in the system temp directory would be a different mount
    // on many setups, and `rename` across filesystems fails with EXDEV.
    let path = Path::new("/some/where/config.json");
    assert_eq!(temp_path(path).parent(), path.parent());
}

#[test]
fn concurrent_writers_receive_distinct_temporary_paths() {
    let path = Path::new("/some/where/config.json");

    assert_ne!(temp_path(path), temp_path(path));
}

#[test]
fn a_taken_temporary_name_is_skipped_for_the_next_candidate() {
    let dir = temp_dir("skip-taken");
    let taken = dir.join("config.json.new-1-1");
    let unused = dir.join("config.json.new-1-2");
    std::fs::write(&taken, b"another writer").unwrap();

    let (temp, _file) = create_first_unused([taken.clone(), unused.clone()]).unwrap();

    assert_eq!(temp, unused);
    assert_eq!(std::fs::read(&taken).unwrap(), b"another writer");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn temporary_creation_gives_up_after_a_bounded_number_of_taken_names() {
    let dir = temp_dir("all-taken");
    let taken = dir.join("config.json.new-1-1");
    std::fs::write(&taken, b"another writer").unwrap();
    let mut attempts = 0;

    let error = create_first_unused(std::iter::repeat(taken.clone()).inspect(|_| attempts += 1))
        .unwrap_err();

    assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
    assert_eq!(attempts, TEMP_NAME_ATTEMPTS);
    assert_eq!(std::fs::read(&taken).unwrap(), b"another writer");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn only_this_stores_abandoned_temporaries_are_removed() {
    let dir = temp_dir("abandoned");
    let path = dir.join("config.json");
    let later = SystemTime::now() + 2 * ABANDONED_AFTER;
    let regular = |name: &str| {
        std::fs::write(dir.join(name), b"leftover").unwrap();
    };
    regular("config.json");
    regular("config.json.new-12-3");
    regular("config.json.new-12-4");
    std::fs::File::options()
        .write(true)
        .open(dir.join("config.json.new-12-4"))
        .unwrap()
        .set_modified(later - ABANDONED_AFTER / 2)
        .unwrap();
    for other in [
        "bookmarks.json.new-1-1",
        "config.json.new-12",
        "config.json.new-12-x",
        "config.json.new-1-2-3",
        "config.json.new--3",
        "xconfig.json.new-1-1",
    ] {
        regular(other);
    }
    create_dir_all(dir.join("config.json.new-5-6")).unwrap();
    std::os::unix::fs::symlink(dir.join("config.json"), dir.join("config.json.new-7-8")).unwrap();

    remove_abandoned_temporaries(&path, later);

    let mut kept: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    kept.sort();
    assert_eq!(
        kept,
        [
            "bookmarks.json.new-1-1",
            "config.json",
            "config.json.new--3",
            "config.json.new-1-2-3",
            "config.json.new-12",
            "config.json.new-12-4",
            "config.json.new-12-x",
            "config.json.new-5-6",
            "config.json.new-7-8",
            "xconfig.json.new-1-1",
        ]
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_sweep_recognises_the_names_this_writer_creates() {
    let dir = temp_dir("sweep-own-names");
    let path = dir.join("registry.json");
    let (temp, _file) = create_temp_file(&path).unwrap();
    let later = SystemTime::now() + 2 * ABANDONED_AFTER;

    remove_abandoned_temporaries(&path, later);

    assert!(!temp.exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_symlink_to_a_directory_opens_and_a_symlink_to_a_file_does_not() {
    let dir = temp_dir("parent-symlink");
    let real = dir.join("real");
    let file = dir.join("file");
    create_dir_all(&real).unwrap();
    std::fs::write(&file, b"x").unwrap();
    let dir_link = dir.join("dir-link");
    let file_link = dir.join("file-link");
    std::os::unix::fs::symlink(&real, &dir_link).unwrap();
    std::os::unix::fs::symlink(&file, &file_link).unwrap();

    assert!(super::open_parent_directory(&dir_link).is_ok());
    let error = super::open_parent_directory(&file_link).unwrap_err();
    assert_eq!(error.raw_os_error(), Some(libc::ENOTDIR));
    std::fs::remove_dir_all(dir).unwrap();
}

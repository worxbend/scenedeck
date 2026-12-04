//! Where tests live and how far one suite may reach into another.

use std::path::{Path, PathBuf};

use crate::architecture_tests::scanner::{source_files, src_root, test_source_files};

/// The test-layout checks read every file only tests compile: out-of-line
/// test modules, every module those declare, and files that are test-only
/// by their own attributes. A walk that missed them would pass vacuously.
#[test]
fn test_sources_are_every_file_only_tests_compile() {
    let tests = test_source_files();
    let production = source_files();
    for file in [
        "architecture_tests/mod.rs",
        "architecture_tests/scanner_tests.rs",
        "controller/refresh_controller/event_loop_tests.rs",
        "controller/state/tests/fixtures.rs",
        "ui/window/tests/assembled_window.rs",
    ] {
        let file = PathBuf::from(file);
        assert!(tests.contains(&file), "{} is a test source", file.display());
        assert!(
            !production.contains(&file),
            "{} is not production",
            file.display()
        );
    }
    assert!(
        tests.iter().all(|file| !production.contains(file)),
        "a file is either production or test-only"
    );
    let unreached: Vec<_> = rust_files_under(&src_root())
        .into_iter()
        .filter(|file| !tests.contains(file) && !production.contains(file))
        .collect();
    assert!(
        unreached.is_empty(),
        "no `mod` declaration reaches these files, so no check reads them; \
         declare them or delete them: {unreached:?}"
    );
}

/// Every `.rs` file under `directory`, relative to `src/`.
fn rust_files_under(directory: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(directory)
        .unwrap_or_else(|error| panic!("cannot list {}: {error}", directory.display()));
    entries
        .map(|entry| entry.expect("directory entry is readable").path())
        .flat_map(|path| {
            if path.is_dir() {
                rust_files_under(&path)
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                vec![path
                    .strip_prefix(src_root())
                    .expect("file stays under src/")
                    .to_path_buf()]
            } else {
                Vec::new()
            }
        })
        .collect()
}

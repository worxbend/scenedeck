//! Crash-safe file replacement.
//!
//! Every local file SceneDeck owns is rewritten whole rather than edited in
//! place, so a write that is interrupted half way through is the difference
//! between "the last setting did not stick" and "the file no longer parses and
//! every setting is gone".

use std::fs::{remove_file, rename, DirBuilder, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// How many taken temporary names a write tries before it gives up. A clash
/// needs a leftover from an earlier process with the same PID, so running
/// out means something keeps creating our names, and looping on it would
/// hang the write lane.
const TEMP_NAME_ATTEMPTS: usize = 16;

/// Replace `path` with `contents`, or leave the existing file untouched.
///
/// `std::fs::write` truncates the target and then fills it, so a crash, a full
/// disk, or two writers racing can leave a file that is empty or half-written.
/// The loaders treat an unparsable file as absent, so that costs the user their
/// whole configuration.
///
/// This writes a sibling temporary file, flushes it all the way to disk, and
/// then renames it over the target. `rename` within a directory is atomic on
/// Linux: a reader sees either the old file or the new one, never a partial
/// one. The temporary has to be a sibling for that to hold — renaming across
/// filesystems fails with `EXDEV`, so it must not go to the system temp
/// directory.
///
/// The `sync_all` matters as much as the rename: without it the rename can
/// reach the disk before the data does, and a crash in that window leaves an
/// empty file — precisely the failure this is here to prevent.
pub(crate) fn write(path: &Path, contents: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    }

    let (temp, mut file) = create_temp_file(path)?;

    // Scoped so the handle is closed before the rename.
    let write_result = (|| {
        file.write_all(contents)?;
        file.sync_all()
    })();

    // In both failure branches below a failed cleanup is harmless: loaders read
    // exact names only, so a leftover temporary is never loaded, and the
    // write or rename error is the one the caller needs to see.
    if let Err(error) = write_result {
        let _ = remove_file(&temp);
        return Err(error);
    }

    if let Err(error) = rename(&temp, path) {
        let _ = remove_file(&temp);
        return Err(error);
    }

    // The rename's durability is only as good as the directory entry's: sync
    // the parent so a crash cannot roll back to the old file after this call
    // has reported success. Best-effort — the data itself is already safe by
    // this point, and a failed directory sync is no reason to tell the caller
    // the write did not happen.
    if let Some(dir) = path.parent() {
        if let Ok(dir_handle) = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_DIRECTORY | libc::O_NONBLOCK | libc::O_NOFOLLOW)
            .open(dir)
        {
            let _ = dir_handle.sync_all();
        }
    }

    Ok(())
}

/// Sibling path used while the new contents are being written.
///
/// The suffix keeps it out of the way of any real file: the loaders look for
/// exact names (`config.json`, `registry.json`), so a leftover `.new-*` from a
/// killed process is ignored rather than read.
fn temp_path(path: &Path) -> PathBuf {
    static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(0);

    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(
        ".new-{}-{}",
        std::process::id(),
        NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed)
    ));
    path.with_file_name(name)
}

/// Create a new sibling without ever truncating another writer's temporary.
///
/// The process ID and monotonic counter make collisions unusual; `create_new`
/// makes them harmless when a stale temporary from a reused PID is present.
fn create_temp_file(path: &Path) -> io::Result<(PathBuf, File)> {
    create_first_unused(std::iter::repeat_with(|| temp_path(path)))
}

/// Create the first of `candidates` that does not exist yet, trying at most
/// [`TEMP_NAME_ATTEMPTS`] of them.
fn create_first_unused(
    candidates: impl IntoIterator<Item = PathBuf>,
) -> io::Result<(PathBuf, File)> {
    for temp in candidates.into_iter().take(TEMP_NAME_ATTEMPTS) {
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temp)
        {
            Ok(file) => return Ok((temp, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        format!("{TEMP_NAME_ATTEMPTS} temporary file names in a row were already taken"),
    ))
}

#[cfg(test)]
mod tests;

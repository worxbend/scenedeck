//! Crash-safe file replacement.
//!
//! Every local file SceneDeck owns is rewritten whole rather than edited in
//! place, so a write that is interrupted half way through is the difference
//! between "the last setting did not stick" and "the file no longer parses and
//! every setting is gone".

use std::ffi::OsStr;
use std::fs::{remove_file, rename, DirBuilder, DirEntry, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

/// How many taken temporary names a write tries before it gives up. A clash
/// needs a leftover from an earlier process with the same PID, so running
/// out means something keeps creating our names, and looping on it would
/// hang the write lane.
const TEMP_NAME_ATTEMPTS: usize = 16;

/// Separates the target's file name from a temporary's PID and counter.
const TEMP_MARKER: &str = ".new-";

/// How old a store's temporary must be before a locked write removes it.
const ABANDONED_AFTER: Duration = Duration::from_secs(60 * 60);

/// Replace `path` with `contents`, or leave the existing file untouched.
///
/// `std::fs::write` truncates the target and then fills it, so a crash, a full
/// disk, or two writers racing can leave a file that is empty or half-written.
/// A file that no longer parses costs the user its contents: startup moves an
/// unparsable config aside and runs on defaults, and an unparsable registry
/// fails to load while every save refuses to replace it.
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
        if let Ok(dir_handle) = open_parent_directory(dir) {
            let _ = dir_handle.sync_all();
        }
    }

    Ok(())
}

/// Open `dir` for a directory fsync. `O_DIRECTORY` still rejects a non-directory
/// after a symlink is followed, so a symlink to the store directory can be synced.
pub(super) fn open_parent_directory(dir: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NONBLOCK)
        .open(dir)
}

/// Sibling path used while the new contents are being written.
///
/// The suffix keeps it out of the way of any real file: the loaders look for
/// exact names (`config.json`, `registry.json`), so a leftover `.new-*` from a
/// killed process is ignored rather than read, until the store's next locked
/// write removes it (see [`remove_abandoned_temporaries`]).
fn temp_path(path: &Path) -> PathBuf {
    static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(0);

    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(
        "{TEMP_MARKER}{}-{}",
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

/// Remove the temporaries a killed writer left beside the store at `path`.
///
/// Call it only while holding the store's lock: then no other store write is
/// between creating its temporary and renaming it. Only regular files named
/// exactly `<file>.new-<pid>-<n>` and untouched for [`ABANDONED_AFTER`] go,
/// so even a write that took no lock, which lasts milliseconds, is spared.
/// Exports take no lock and never call this.
///
/// Best-effort: a leftover that stays is ignored by the loaders, so a failure
/// here, or an entry it cannot read, is logged or skipped and never fails the
/// transaction that holds the lock. The next locked write looks again.
pub(crate) fn remove_abandoned_temporaries(path: &Path, now: SystemTime) {
    let (Some(dir), Some(file_name)) = (path.parent(), path.file_name()) else {
        return;
    };
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            tracing::debug!(%error, dir = %dir.display(), "could not list stale temporaries");
            return;
        }
    };
    for entry in entries.flatten() {
        if is_temp_name_of(file_name, &entry.file_name()) && is_abandoned(&entry, now) {
            if let Err(error) = remove_file(entry.path()) {
                let temp = entry.path();
                tracing::debug!(%error, temp = %temp.display(), "could not remove a stale temporary");
            }
        }
    }
}

/// Whether `candidate` has the shape [`temp_path`] gives `file_name`.
fn is_temp_name_of(file_name: &OsStr, candidate: &OsStr) -> bool {
    let Some(suffix) = candidate
        .as_bytes()
        .strip_prefix(file_name.as_bytes())
        .and_then(|rest| rest.strip_prefix(TEMP_MARKER.as_bytes()))
    else {
        return false;
    };
    let is_number = |part: &[u8]| !part.is_empty() && part.iter().all(u8::is_ascii_digit);
    let mut parts = suffix.split(|&byte| byte == b'-');
    matches!(
        (parts.next(), parts.next(), parts.next()),
        (Some(pid), Some(counter), None) if is_number(pid) && is_number(counter)
    )
}

/// A regular file, not a link, last written at least [`ABANDONED_AFTER`]
/// before `now`. A modification time ahead of `now` counts as fresh.
fn is_abandoned(entry: &DirEntry, now: SystemTime) -> bool {
    // DirEntry::metadata does not follow a symlink.
    entry.metadata().is_ok_and(|metadata| {
        metadata.is_file()
            && metadata.modified().is_ok_and(|modified| {
                now.duration_since(modified)
                    .is_ok_and(|age| age >= ABANDONED_AFTER)
            })
    })
}

#[cfg(test)]
mod tests;

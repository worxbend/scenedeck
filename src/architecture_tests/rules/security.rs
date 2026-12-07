//! Where secrets and files may be read and written.

use crate::architecture_tests::scanner::{source_violations, violations, Forbidden};

/// The keyring crates: the Entry API and the Secret Service store.
const KEYRING_API: &[Forbidden] = &[
    Forbidden::PathPrefix("keyring_core"),
    Forbidden::PathPrefix("dbus_secret_service_keyring_store"),
];

/// OBS passwords go through one port.
///
/// `CredentialStore` is the only way to read or write a password. The
/// keyring crates stay in `storage::secret`. The controller's dependencies
/// build the one production store. The controller and the Settings editor
/// once had a keyring trait each, so a fix to one path missed the other.
#[test]
fn the_keyring_is_reached_only_through_the_credential_store() {
    let mut offenders = violations("", KEYRING_API, &["storage/secret"]);
    offenders.extend(violations(
        "",
        &[Forbidden::PathPrefix("crate::storage::secret")],
        &["controller/dependencies.rs", "storage/secret"],
    ));

    assert!(
        offenders.is_empty(),
        "Read and write OBS passwords through `CredentialStore`; only \
         src/storage/secret uses the keyring crates, and only \
         src/controller/dependencies.rs builds the production store \
         (`src/storage/secret` may name itself):\n{}",
        offenders.join("\n")
    );
}

#[test]
fn keyring_api_bans_match_both_keyring_crates() {
    for source in [
        "use keyring_core::Entry;",
        "fn f() { let _ = dbus_secret_service_keyring_store::Store::new(); }",
    ] {
        assert!(
            !source_violations(source, KEYRING_API).is_empty(),
            "scanner missed {source}"
        );
    }
}

/// Reading the OBS password as text, by method or by path. Methods are
/// matched by name; no other type has an `expose` method.
const PASSWORD_TEXT: &[Forbidden] = &[
    Forbidden::MethodCall("expose"),
    Forbidden::PathSuffix("ObsPassword::expose"),
];

/// The places the password must leave as text: the keyring, the OBS
/// handshake and the Settings password field.
const PASSWORD_TEXT_READERS: &[&str] = &[
    "storage/secret",
    "obs/connect.rs",
    "ui/pages/settings/connections.rs",
];

/// Only the three places that hand the password on read its text.
///
/// `ObsPassword` redacts its `Debug` and has no `Display`, so a password in
/// a logged structure cannot leak by formatting. `expose` is the one way
/// around that, so every call to it is a place a leak could start.
#[test]
fn the_password_text_is_read_only_where_it_leaves_as_text() {
    let offenders = violations("", PASSWORD_TEXT, PASSWORD_TEXT_READERS);

    assert!(
        offenders.is_empty(),
        "Pass the `ObsPassword` itself; only the keyring adapter, the OBS \
         handshake and the Settings password field call `expose`:\n{}",
        offenders.join("\n")
    );
}

/// Macros that turn their arguments into text for a log, a panic message, a
/// writer or a label.
const FORMATTING_MACROS: &[&str] = &[
    "format",
    "format_args",
    "print",
    "println",
    "eprint",
    "eprintln",
    "write",
    "writeln",
    "panic",
    "assert",
    "assert_eq",
    "assert_ne",
    "debug_assert",
    "debug_assert_eq",
    "debug_assert_ne",
    "unreachable",
    "todo",
    "unimplemented",
    "trace",
    "debug",
    "info",
    "warn",
    "error",
    "event",
    "span",
    "trace_span",
    "debug_span",
    "info_span",
    "warn_span",
    "error_span",
    "fl",
];

const PASSWORD_TEXT_IN_FORMATTING: &[Forbidden] = &[
    Forbidden::InMacro {
        macros: FORMATTING_MACROS,
        term: &PASSWORD_TEXT[0],
    },
    Forbidden::InMacro {
        macros: FORMATTING_MACROS,
        term: &PASSWORD_TEXT[1],
    },
];

/// The password text never reaches a log line, a panic or a label.
///
/// This holds in the three files that may read the text too: they hand it
/// to the keyring, `obws` or a password entry, never to a formatter.
#[test]
fn the_password_text_is_never_formatted() {
    let offenders = violations("", PASSWORD_TEXT_IN_FORMATTING, &[]);

    assert!(
        offenders.is_empty(),
        "Never format `ObsPassword::expose`; log that a password is set, not \
         what it is:\n{}",
        offenders.join("\n")
    );
}

#[test]
fn password_text_bans_match_calls_and_paths_inside_formatting_macros() {
    for source in [
        "fn f(p: &ObsPassword) { tracing::debug!(password = %p.expose(), \"connect\"); }",
        "fn f(p: &ObsPassword) -> String { format!(\"{}\", p.expose()) }",
        "fn f(p: Option<&ObsPassword>) { warn!(\"{:?}\", p.map(ObsPassword::expose)); }",
        "fn f(p: &ObsPassword) { fl!(\"password-hint\", value = p.expose()); }",
    ] {
        assert!(
            !source_violations(source, PASSWORD_TEXT_IN_FORMATTING).is_empty(),
            "scanner missed {source}"
        );
    }
    for source in [
        "fn f(p: &ObsPassword) { keyring_entry.set_password(p.expose()); }",
        "fn f(p: &ObsPassword) { debug!(\"{:?}\", p); }",
        "fn f(p: Option<&ObsPassword>) { info!(has_password = p.is_some()); }",
    ] {
        assert!(
            source_violations(source, PASSWORD_TEXT_IN_FORMATTING).is_empty(),
            "scanner flagged {source}"
        );
    }
}

/// Paths that create, replace, move or delete files and directories.
const FILE_WRITES: &[Forbidden] = &[
    Forbidden::PathSuffix("fs::write"),
    Forbidden::PathSuffix("fs::rename"),
    Forbidden::PathSuffix("fs::copy"),
    Forbidden::PathSuffix("fs::hard_link"),
    Forbidden::PathSuffix("fs::create_dir"),
    Forbidden::PathSuffix("fs::create_dir_all"),
    Forbidden::PathSuffix("fs::remove_file"),
    Forbidden::PathSuffix("fs::remove_dir"),
    Forbidden::PathSuffix("fs::remove_dir_all"),
    Forbidden::PathSuffix("fs::set_permissions"),
    Forbidden::PathSuffix("File::create"),
    Forbidden::PathSuffix("File::create_new"),
    Forbidden::AnySegment("OpenOptions"),
    Forbidden::AnySegment("DirBuilder"),
];

/// Only storage writes files.
///
/// `storage::atomic` replaces a file through a flushed sibling temporary
/// and a rename, in an owner-only directory, so a crash or a full disk
/// never leaves half a file. A write anywhere else would skip that.
#[test]
fn only_storage_writes_files() {
    let offenders = violations("", FILE_WRITES, &["storage"]);

    assert!(
        offenders.is_empty(),
        "Write files through src/storage/ (`storage::atomic::write`), which \
         replaces them atomically:\n{}",
        offenders.join("\n")
    );
}

/// Paths that read a whole file's contents.
const FILE_READS: &[Forbidden] = &[
    Forbidden::PathSuffix("fs::read"),
    Forbidden::PathSuffix("fs::read_to_string"),
    Forbidden::PathSuffix("File::open"),
];

/// Files are read only through `storage::small_file`.
///
/// It opens without following symlinks and without blocking on a FIFO,
/// checks the opened inode is a regular file, and caps the bytes read. A
/// plain `fs::read_to_string` does none of that.
#[test]
fn files_are_read_only_through_small_file() {
    let offenders = violations("", FILE_READS, &["storage/small_file.rs"]);

    assert!(
        offenders.is_empty(),
        "Read files with `storage::small_file::read_to_string` and a size \
         limit:\n{}",
        offenders.join("\n")
    );
}

#[test]
fn file_bans_match_qualified_imported_and_tokio_paths() {
    for (source, forbidden) in [
        ("fn f() { std::fs::write(PATH, b\"x\").ok(); }", FILE_WRITES),
        ("use std::fs::{remove_file, rename};", FILE_WRITES),
        ("fn f() { let _ = fs::OpenOptions::new(); }", FILE_WRITES),
        ("fn f() { let _ = File::create(PATH); }", FILE_WRITES),
        (
            "async fn f() { tokio::fs::write(PATH, b\"x\").await.ok(); }",
            FILE_WRITES,
        ),
        (
            "fn f() { let _ = std::fs::read_to_string(PATH); }",
            FILE_READS,
        ),
        ("use std::fs::read;", FILE_READS),
        ("fn f() { let _ = std::fs::File::open(PATH); }", FILE_READS),
    ] {
        assert!(
            !source_violations(source, forbidden).is_empty(),
            "scanner missed {source}"
        );
    }
    for (source, forbidden) in [
        ("use std::os::unix::fs::OpenOptionsExt;", FILE_WRITES),
        ("fn f(w: &mut W) { w.write(b\"x\").ok(); }", FILE_WRITES),
        (
            "fn f() { small_file::read_to_string(PATH, LIMIT).ok(); }",
            FILE_READS,
        ),
        ("fn f() { let _ = std::fs::read_dir(PATH); }", FILE_READS),
    ] {
        assert!(
            source_violations(source, forbidden).is_empty(),
            "scanner flagged {source}"
        );
    }
}

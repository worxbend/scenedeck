//! Build script for GTK resources.
//!
//! Cargo runs `build.rs` before compiling the crate. Here we call
//! `glib-compile-resources` so GTK can load the app's SVG icon from an
//! embedded GResource instead of loose files on disk.
//!
//! The resource manifest is the only list of embedded files: Cargo learns
//! which files to watch from `glib-compile-resources --generate-dependencies`,
//! so adding a `<file>` to the manifest needs no change here.

use std::env;
use std::ffi::OsStr;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const MANIFEST: &str = "resources/scenedeck.gresource.xml";
/// Directory the manifest's `<file>` names are resolved against. The app
/// icon lives in `assets/`, the one copy that packaging also installs.
const SOURCE_DIR: &str = "assets";
const COMPILER: &str = "glib-compile-resources";
const COMPILER_PACKAGE: &str = "libglib2.0-bin (Debian/Ubuntu) or glib2 (Fedora/Arch)";
const XMLLINT_PACKAGE: &str = "libxml2-utils (Debian/Ubuntu) or libxml2 (Fedora/Arch)";

fn main() {
    println!("cargo:rerun-if-changed={MANIFEST}");
    println!("cargo:rerun-if-env-changed=XMLLINT");

    require_xmllint_for_stripblanks();
    for dependency in resource_dependencies() {
        println!("cargo:rerun-if-changed={dependency}");
    }
    compile_resources();
}

/// `glib-compile-resources` only warns and embeds the unstripped file when
/// `xml-stripblanks` is requested but xmllint is missing, so the resource
/// bytes would depend on the build host. Fail instead.
fn require_xmllint_for_stripblanks() {
    let manifest = std::fs::read_to_string(MANIFEST)
        .unwrap_or_else(|error| panic!("failed to read {MANIFEST}: {error}"));
    if manifest.contains("xml-stripblanks") && !xmllint_available() {
        panic!(
            "{MANIFEST} asks for xml-stripblanks, which needs xmllint; \
             install {XMLLINT_PACKAGE} or point XMLLINT at the binary"
        );
    }
}

/// Mirrors how `glib-compile-resources` finds the tool: `XMLLINT` when set,
/// otherwise an executable `xmllint` on `PATH`.
fn xmllint_available() -> bool {
    if env::var_os("XMLLINT").is_some_and(|path| !path.is_empty()) {
        return true;
    }
    env::var_os("PATH").is_some_and(|path| {
        env::split_paths(&path).any(|directory| is_executable(&directory.join("xmllint")))
    })
}

fn is_executable(path: &Path) -> bool {
    path.metadata()
        .is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
}

fn resource_dependencies() -> Vec<String> {
    let output = run_compiler(&[OsStr::new("--generate-dependencies")]);
    String::from_utf8(output.stdout)
        .unwrap_or_else(|error| panic!("{COMPILER} listed a non-UTF-8 path: {error}"))
        .lines()
        .map(str::to_owned)
        .collect()
}

fn compile_resources() {
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR is set by Cargo"));
    let target = out_dir.join("scenedeck.gresource");
    run_compiler(&[OsStr::new("--target"), target.as_os_str()]);
}

fn run_compiler(arguments: &[&OsStr]) -> Output {
    let output = Command::new(COMPILER)
        .arg(MANIFEST)
        .args(["--sourcedir", SOURCE_DIR])
        .args(arguments)
        .output()
        .unwrap_or_else(|error| {
            panic!("failed to run {COMPILER} (install {COMPILER_PACKAGE}): {error}")
        });
    if !output.status.success() {
        panic!(
            "{COMPILER} {arguments:?} failed with {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    output
}

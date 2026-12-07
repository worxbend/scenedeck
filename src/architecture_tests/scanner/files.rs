//! The source files the scanner reads, found by following `mod`.
//!
//! A path is accepted only when every component stays inside the tree, the
//! opened inode is a regular file, and its canonical path stays under `src`.
//! Symlinks and FIFOs never contribute bytes.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::OpenOptions;
use std::io::{self, Read};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Component, Path, PathBuf};
use std::sync::LazyLock;
use syn::visit::{self, Visit};

use super::cfg::{test_only, visit_production};

/// Bytes one source or catalog file may contribute. Larger inputs are refused
/// before the rest of the file is read.
pub(in crate::architecture_tests) const SOURCE_TEXT_LIMIT: u64 = 1024 * 1024;

pub(in crate::architecture_tests) fn src_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

pub(in crate::architecture_tests) fn read_source(path: &Path) -> String {
    if !relative_stays_inside(path) {
        panic!("module escapes src/: {}", path.display());
    }
    let root = src_root();
    let absolute = root.join(path);
    let canonical_root = canonicalize_of(&root);
    let canonical = canonicalize_of(&absolute);
    if !canonical.starts_with(&canonical_root) {
        panic!("module escapes src/: {}", path.display());
    }
    read_regular_utf8(&absolute, SOURCE_TEXT_LIMIT)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()))
}

/// UTF-8 from a regular file opened without following a final symlink and
/// without blocking on a FIFO. The byte cap covers growth after the size check.
pub(in crate::architecture_tests) fn read_regular_utf8(
    path: &Path,
    limit: u64,
) -> io::Result<String> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
        .open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "expected a regular file",
        ));
    }
    if metadata.len() > limit {
        return Err(too_large());
    }
    let mut bytes = Vec::new();
    file.take(limit.saturating_add(1)).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(too_large());
    }
    String::from_utf8(bytes).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

/// Every regular `.rs` file under `directory`, relative to canonical `src`.
/// Directory symlinks are not entered. Each inode is visited once. A file
/// whose canonical path leaves `src` is omitted.
pub(in crate::architecture_tests) fn rust_files_under(directory: &Path) -> Vec<PathBuf> {
    let canonical_src = canonicalize_of(&src_root());
    let mut seen = BTreeSet::new();
    if let Ok(metadata) = std::fs::symlink_metadata(directory) {
        seen.insert(inode_of(&metadata));
    }
    let mut files = Vec::new();
    collect_rust_files(directory, &canonical_src, &mut seen, &mut files);
    files.sort();
    files
}

fn collect_rust_files(
    directory: &Path,
    canonical_src: &Path,
    seen: &mut BTreeSet<(u64, u64)>,
    files: &mut Vec<PathBuf>,
) {
    let entries = std::fs::read_dir(directory)
        .unwrap_or_else(|error| panic!("cannot list {}: {error}", directory.display()));
    for entry in entries {
        let path = entry
            .unwrap_or_else(|error| panic!("cannot list {}: {error}", directory.display()))
            .path();
        let metadata = std::fs::symlink_metadata(&path)
            .unwrap_or_else(|error| panic!("cannot inspect {}: {error}", path.display()));
        if metadata.file_type().is_symlink() || !seen.insert(inode_of(&metadata)) {
            continue;
        }
        if metadata.is_dir() {
            collect_rust_files(&path, canonical_src, seen, files);
        } else if metadata.is_file() && path.extension().is_some_and(|extension| extension == "rs")
        {
            let canonical = canonicalize_of(&path);
            let Ok(relative) = canonical.strip_prefix(canonical_src) else {
                continue;
            };
            if relative_stays_inside(relative) {
                files.push(relative.to_path_buf());
            }
        }
    }
}

fn canonicalize_of(path: &Path) -> PathBuf {
    std::fs::canonicalize(path)
        .unwrap_or_else(|error| panic!("cannot resolve {}: {error}", path.display()))
}

fn inode_of(metadata: &std::fs::Metadata) -> (u64, u64) {
    (metadata.dev(), metadata.ino())
}

fn relative_stays_inside(path: &Path) -> bool {
    let mut saw_name = false;
    for component in path.components() {
        match component {
            Component::Normal(_) => saw_name = true,
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return false,
        }
    }
    saw_name
}

fn too_large() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "file exceeds the byte limit")
}

fn is_regular_file(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_file())
}

/// The module `file` defines, as the segments that follow `crate::`.
///
/// `ui/pages/settings.rs` and `ui/pages/settings/mod.rs` both define
/// `ui::pages::settings`; the crate roots `lib.rs` and `main.rs` define none.
pub(in crate::architecture_tests) fn file_module(file: &Path) -> Vec<String> {
    let mut module: Vec<String> = file
        .with_extension("")
        .iter()
        .map(|component| component.to_string_lossy().into_owned())
        .collect();
    let root = module.len() == 1 && matches!(module[0].as_str(), "lib" | "main");
    if root || module.last().is_some_and(|name| name == "mod") {
        module.pop();
    }
    module
}

/// Which builds compile a module file.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Compiled {
    Always,
    OnlyInTests,
}

/// Every module file under `src/`, relative to it, and which builds compile
/// it. Walked once per test run: the files do not change under it.
static MODULE_TREE: LazyLock<BTreeMap<PathBuf, Compiled>> = LazyLock::new(walk_module_tree);

/// Production module files, including modules declared after test-only items.
pub(in crate::architecture_tests) fn source_files() -> Vec<PathBuf> {
    files_compiled(Compiled::Always)
}

/// Module files that only tests compile: the files of test-only modules
/// such as `x/tests.rs`, every module they declare, and files whose own
/// attributes make them test-only.
pub(in crate::architecture_tests) fn test_source_files() -> Vec<PathBuf> {
    files_compiled(Compiled::OnlyInTests)
}

fn files_compiled(compiled: Compiled) -> Vec<PathBuf> {
    let files: Vec<PathBuf> = MODULE_TREE
        .iter()
        .filter(|(_, builds)| **builds == compiled)
        .map(|(path, _)| path.clone())
        .collect();
    assert!(!files.is_empty(), "found no module files to check");
    files
}

/// Follow every `mod` declaration from the crate roots. A file is test-only
/// when its own attributes say so, when its declaration is test-only, or
/// when a test-only file declares it.
fn walk_module_tree() -> BTreeMap<PathBuf, Compiled> {
    let root = src_root();
    let mut pending = vec![
        (PathBuf::from("lib.rs"), false),
        (PathBuf::from("main.rs"), false),
    ];
    let mut tree = BTreeMap::new();
    while let Some((path, declared_test_only)) = pending.pop() {
        if tree.contains_key(&path) {
            continue;
        }
        let source = read_source(&path);
        let syntax = syn::parse_file(&source)
            .unwrap_or_else(|error| panic!("cannot parse {}: {error}", path.display()));
        let file_test_only = declared_test_only || test_only(&syntax.attrs);
        pending.extend(
            declared_modules(&root.join(&path), &syntax)
                .into_iter()
                .map(|module| {
                    let child = module.path.strip_prefix(&root).unwrap_or_else(|_| {
                        panic!("module escapes src/: {}", module.path.display())
                    });
                    if !relative_stays_inside(child) {
                        panic!("module escapes src/: {}", child.display());
                    }
                    (child.to_path_buf(), file_test_only || module.test_only)
                }),
        );
        let compiled = if file_test_only {
            Compiled::OnlyInTests
        } else {
            Compiled::Always
        };
        tree.insert(path, compiled);
    }
    tree
}

/// The files of the production modules that `syntax`, read from `path`,
/// declares out of line.
pub(in crate::architecture_tests) fn module_files(path: &Path, syntax: &syn::File) -> Vec<PathBuf> {
    declared_modules(path, syntax)
        .into_iter()
        .filter(|module| !module.test_only)
        .map(|module| module.path)
        .collect()
}

/// An out-of-line `mod` declaration: the file it loads, and whether the
/// declaration or an enclosing inline module is test-only.
struct DeclaredModule {
    path: PathBuf,
    test_only: bool,
}

fn declared_modules(path: &Path, syntax: &syn::File) -> Vec<DeclaredModule> {
    let parent = path
        .parent()
        .expect("source has a parent directory")
        .to_path_buf();
    let stem = path.file_stem().expect("source has a file name");
    let directory = if ["lib", "main", "mod"].iter().any(|name| stem == *name) {
        parent.clone()
    } else {
        parent.join(stem)
    };
    let mut visitor = ModuleFiles {
        directory,
        path_directory: parent,
        inside_test_only: false,
        modules: Vec::new(),
    };
    visitor.visit_file(syntax);
    visitor.modules
}

struct ModuleFiles {
    directory: PathBuf,
    path_directory: PathBuf,
    inside_test_only: bool,
    modules: Vec<DeclaredModule>,
}

impl<'ast> Visit<'ast> for ModuleFiles {
    visit_production! { visit_item_fn(ItemFn), visit_item_impl(ItemImpl) }

    fn visit_item_mod(&mut self, node: &'ast syn::ItemMod) {
        let test_only = self.inside_test_only || test_only(&node.attrs);
        let explicit = node.attrs.iter().find_map(|attr| {
            if !attr.path().is_ident("path") {
                return None;
            }
            match &attr.meta {
                syn::Meta::NameValue(meta) => match &meta.value {
                    syn::Expr::Lit(literal) => match &literal.lit {
                        syn::Lit::Str(path) => {
                            let relative = PathBuf::from(path.value());
                            if !relative_stays_inside(&relative) {
                                panic!("#[path] escapes its module: {}", path.value());
                            }
                            Some(self.path_directory.join(relative))
                        }
                        _ => None,
                    },
                    _ => None,
                },
                _ => None,
            }
        });
        let directory = explicit.unwrap_or_else(|| self.directory.join(node.ident.to_string()));
        if node.content.is_some() {
            let parent_directory = std::mem::replace(&mut self.directory, directory.clone());
            let parent_path = std::mem::replace(&mut self.path_directory, directory);
            let parent_test_only = std::mem::replace(&mut self.inside_test_only, test_only);
            visit::visit_item_mod(self, node);
            self.directory = parent_directory;
            self.path_directory = parent_path;
            self.inside_test_only = parent_test_only;
        } else {
            let path = if node.attrs.iter().any(|attr| attr.path().is_ident("path")) {
                directory
            } else if is_regular_file(&directory.with_extension("rs")) {
                directory.with_extension("rs")
            } else {
                directory.join("mod.rs")
            };
            self.modules.push(DeclaredModule { path, test_only });
        }
    }
}

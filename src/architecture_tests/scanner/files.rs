//! The source files the scanner reads, found by following `mod`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use syn::visit::{self, Visit};

use super::cfg::{test_only, visit_production};

pub(in crate::architecture_tests) fn src_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

pub(super) fn read_source(path: &Path) -> String {
    std::fs::read_to_string(src_root().join(path))
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()))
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
                    let child = module
                        .path
                        .strip_prefix(&root)
                        .expect("module stays under src/")
                        .to_path_buf();
                    (child, file_test_only || module.test_only)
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
                        syn::Lit::Str(path) => Some(self.path_directory.join(path.value())),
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
            } else if directory.with_extension("rs").is_file() {
                directory.with_extension("rs")
            } else {
                directory.join("mod.rs")
            };
            self.modules.push(DeclaredModule { path, test_only });
        }
    }
}

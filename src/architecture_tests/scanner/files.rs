//! The production source files the scanner reads, found by following `mod`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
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
pub(super) fn file_module(file: &Path) -> Vec<String> {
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

/// Production module files, including modules declared after test-only items.
pub(in crate::architecture_tests) fn source_files() -> Vec<PathBuf> {
    let root = src_root();
    let mut pending = vec![PathBuf::from("lib.rs"), PathBuf::from("main.rs")];
    let mut files = BTreeSet::new();
    while let Some(path) = pending.pop() {
        if files.contains(&path) {
            continue;
        }
        let source = read_source(&path);
        let syntax = syn::parse_file(&source)
            .unwrap_or_else(|error| panic!("cannot parse {}: {error}", path.display()));
        if !test_only(&syntax.attrs) {
            pending.extend(
                module_files(&root.join(&path), &syntax)
                    .into_iter()
                    .map(|child| {
                        child
                            .strip_prefix(&root)
                            .expect("module stays under src/")
                            .to_path_buf()
                    }),
            );
            files.insert(path);
        }
    }
    assert!(!files.is_empty(), "found no production sources to check");
    files.into_iter().collect()
}

pub(in crate::architecture_tests) fn module_files(path: &Path, syntax: &syn::File) -> Vec<PathBuf> {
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
        files: Vec::new(),
    };
    visitor.visit_file(syntax);
    visitor.files
}

struct ModuleFiles {
    directory: PathBuf,
    path_directory: PathBuf,
    files: Vec<PathBuf>,
}

impl<'ast> Visit<'ast> for ModuleFiles {
    visit_production! { visit_item_fn(ItemFn), visit_item_impl(ItemImpl) }

    fn visit_item_mod(&mut self, node: &'ast syn::ItemMod) {
        if test_only(&node.attrs) {
            return;
        }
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
            visit::visit_item_mod(self, node);
            self.directory = parent_directory;
            self.path_directory = parent_path;
        } else {
            let path = if node.attrs.iter().any(|attr| attr.path().is_ident("path")) {
                directory
            } else if directory.with_extension("rs").is_file() {
                directory.with_extension("rs")
            } else {
                directory.join("mod.rs")
            };
            self.files.push(path);
        }
    }
}

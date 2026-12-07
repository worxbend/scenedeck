//! The layout of test modules: their visibility, how they are mounted and
//! which other suites they reach into. Unlike the boundary walk, this one
//! reads test-only items.

use std::collections::BTreeSet;
use std::path::Path;

use syn::parse::discouraged::Speculative;
use syn::parse::{ParseStream, Parser};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};

use super::files::file_module;
use super::visitor::{imported_paths, resolve_relative};

/// The lines of one file that break a test-layout rule.
#[derive(Default)]
pub(in crate::architecture_tests) struct TestLayout {
    /// `mod` items for a tests module declared with any visibility but
    /// private.
    pub(in crate::architecture_tests) public_tests_modules: BTreeSet<usize>,
    /// `mod` items that carry a `#[path]` attribute.
    pub(in crate::architecture_tests) path_mounts: BTreeSet<usize>,
    /// Lines that name a tests module, or an item inside it, from outside
    /// that module and its owner.
    pub(in crate::architecture_tests) borrowed_fixtures: BTreeSet<usize>,
    /// Lines that name `current_exe`, the way a test starts the test binary
    /// again.
    pub(in crate::architecture_tests) test_binary_re_execs: BTreeSet<usize>,
}

/// Read the test layout of `source`, the file at `file` relative to `src/`.
pub(in crate::architecture_tests) fn test_layout(file: &Path, source: &str) -> TestLayout {
    let syntax = syn::parse_file(source).expect("architecture scanner requires valid Rust");
    let mut visitor = TestLayoutVisitor {
        module: file_module(file),
        layout: TestLayout::default(),
    };
    visitor.visit_file(&syntax);
    visitor.layout
}

/// Whether a module of this name holds tests: `tests`, or a second suite
/// named `<topic>_tests`.
fn is_tests_module(name: &str) -> bool {
    name == "tests" || name.ends_with("_tests")
}

struct TestLayoutVisitor {
    /// The module being walked, as the segments that follow `crate::`.
    module: Vec<String>,
    layout: TestLayout,
}

impl TestLayoutVisitor {
    fn check_path(&mut self, segments: &[String], span: proc_macro2::Span) {
        if segments.last().is_some_and(|name| name == "current_exe") {
            self.layout.test_binary_re_execs.insert(span.start().line);
        }
        let borrowed = match named_tests_module(&self.module, segments) {
            NamedTests::None => false,
            NamedTests::Unresolved => true,
            NamedTests::At(suite) => !self.may_name(&suite),
        };
        if borrowed {
            self.layout.borrowed_fixtures.insert(span.start().line);
        }
    }

    /// A tests module is named by its own code and by the module that
    /// declares it, never by a sibling, a child of its owner or another
    /// suite.
    fn may_name(&self, suite: &[String]) -> bool {
        let suite = &suite[1..];
        let owner = &suite[..suite.len() - 1];
        self.module.starts_with(suite) || self.module == owner
    }

    /// Visit the paths in macro arguments. Items and expressions use the
    /// Rust walk. Any other grammar is walked for paths the same way as
    /// the boundary scanner.
    fn visit_macro_tokens(&mut self, tokens: proc_macro2::TokenStream) {
        if let Ok(syntax) = syn::parse2::<syn::File>(tokens.clone()) {
            self.visit_file(&syntax);
        } else if let Ok(expressions) =
            syn::punctuated::Punctuated::<syn::Expr, syn::Token![,]>::parse_terminated
                .parse2(tokens.clone())
        {
            for expression in &expressions {
                self.visit_expr(expression);
            }
        } else {
            let scan = |input: ParseStream<'_>| self.scan_macro_paths(input);
            scan.parse2(tokens).expect("token stream can be traversed");
        }
    }

    fn scan_macro_paths(&mut self, input: ParseStream<'_>) -> syn::Result<()> {
        while !input.is_empty() {
            let fork = input.fork();
            if let Ok(path) = fork.parse::<syn::Path>() {
                input.advance_to(&fork);
                self.visit_path(&path);
            } else {
                let token: proc_macro2::TokenTree = input.parse()?;
                if let proc_macro2::TokenTree::Group(group) = &token {
                    self.visit_macro_tokens(group.stream());
                }
            }
        }
        Ok(())
    }
}

impl<'ast> Visit<'ast> for TestLayoutVisitor {
    fn visit_item_mod(&mut self, node: &'ast syn::ItemMod) {
        let line = node.ident.span().start().line;
        let name = node.ident.to_string();
        if is_tests_module(&name) && !matches!(node.vis, syn::Visibility::Inherited) {
            self.layout.public_tests_modules.insert(line);
        }
        if node.attrs.iter().any(|attr| attr.path().is_ident("path")) {
            self.layout.path_mounts.insert(line);
        }
        self.module.push(name);
        visit::visit_item_mod(self, node);
        self.module.pop();
    }

    fn visit_item_use(&mut self, node: &'ast syn::ItemUse) {
        for (path, span, _) in imported_paths(&node.tree) {
            self.check_path(&path, span);
        }
    }

    fn visit_path(&mut self, path: &'ast syn::Path) {
        let segments: Vec<_> = path.segments.iter().map(|s| s.ident.to_string()).collect();
        self.check_path(&segments, path.span());
        visit::visit_path(self, path);
    }

    fn visit_macro(&mut self, node: &'ast syn::Macro) {
        self.visit_path(&node.path);
        self.visit_macro_tokens(node.tokens.clone());
    }
}

/// The tests module a path names, if any.
enum NamedTests {
    /// No segment of the path is a tests module.
    None,
    /// The `crate::` path of the tests module, ending at its name.
    At(Vec<String>),
    /// A tests module reached through an imported name, such as
    /// `action_catalog::tests::connected`. A module cannot name its own
    /// tests that way, so it is always another module's suite.
    Unresolved,
}

/// The tests module that `segments`, written inside `module`, names.
///
/// `self::` and `super::` resolve against `module`, and a path that starts
/// at a tests module names the child of `module`. A `<topic>_tests` segment
/// names a module when more of the path follows it, or when the path has
/// another segment and is rooted at `crate`, `self` or `super`. A one-segment
/// name such as `for_borrow_tests` is not a suite.
fn named_tests_module(module: &[String], segments: &[String]) -> NamedTests {
    let resolved = if names_tests_module_at(segments, 0) {
        std::iter::once("crate".to_string())
            .chain(module.iter().cloned())
            .chain(segments.iter().cloned())
            .collect()
    } else {
        resolve_relative(module, segments)
    };
    let Some(index) = (0..resolved.len()).find(|index| names_tests_module_at(&resolved, *index))
    else {
        return NamedTests::None;
    };
    if resolved[0] == "crate" {
        NamedTests::At(resolved[..=index].to_vec())
    } else {
        NamedTests::Unresolved
    }
}

/// Whether segment `index` of `segments` is a tests module.
fn names_tests_module_at(segments: &[String], index: usize) -> bool {
    let Some(segment) = segments.get(index) else {
        return false;
    };
    if segment == "tests" {
        return true;
    }
    if !is_tests_module(segment) || segments.len() < 2 {
        return false;
    }
    index + 1 < segments.len() || rooted_module_path(segments)
}

fn rooted_module_path(segments: &[String]) -> bool {
    matches!(
        segments.first().map(String::as_str),
        Some("crate" | "self" | "super")
    )
}

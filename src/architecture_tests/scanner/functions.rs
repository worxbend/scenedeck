//! The production functions of a file and the lines each one spans.

use syn::spanned::Spanned;
use syn::visit::{self, Visit};

use super::cfg::test_only;

/// One production function: its name inside the file and its length.
pub(in crate::architecture_tests) struct FunctionLines {
    /// The path from the file to the function: `name` for a free function,
    /// `Type::name` for an inherent one, `<Type as Trait>::name` for a trait
    /// method, `Trait::name` for a default method and `outer::name` for a
    /// function nested in a module or in another function.
    pub(in crate::architecture_tests) name: String,
    /// Lines from the signature to the closing brace. Attributes and doc
    /// comments do not count: documenting a function never makes it longer.
    pub(in crate::architecture_tests) lines: usize,
}

/// Every production function with a body in `source`: free functions,
/// associated functions and default trait methods, nested ones included.
/// Test-only items and everything inside them never count.
pub(in crate::architecture_tests) fn function_lines(source: &str) -> Vec<FunctionLines> {
    let syntax = syn::parse_file(source).expect("architecture scanner requires valid Rust");
    let mut functions = Functions::default();
    functions.visit_file(&syntax);
    functions.measured
}

#[derive(Default)]
struct Functions {
    /// The names of the items around the one being visited.
    scope: Vec<String>,
    measured: Vec<FunctionLines>,
}

impl Functions {
    fn measure(&mut self, signature: &syn::Signature, body: &syn::Block) {
        let mut path = self.scope.clone();
        path.push(signature.ident.to_string());
        self.measured.push(FunctionLines {
            name: path.join("::"),
            lines: body.span().end().line + 1 - signature.span().start().line,
        });
    }

    fn within(&mut self, segment: String, visit_inside: impl FnOnce(&mut Self)) {
        self.scope.push(segment);
        visit_inside(self);
        self.scope.pop();
    }
}

impl<'ast> Visit<'ast> for Functions {
    fn visit_item_fn(&mut self, node: &'ast syn::ItemFn) {
        if !test_only(&node.attrs) {
            self.measure(&node.sig, &node.block);
            self.within(node.sig.ident.to_string(), |inner| {
                visit::visit_item_fn(inner, node);
            });
        }
    }

    fn visit_impl_item_fn(&mut self, node: &'ast syn::ImplItemFn) {
        if !test_only(&node.attrs) {
            self.measure(&node.sig, &node.block);
            self.within(node.sig.ident.to_string(), |inner| {
                visit::visit_impl_item_fn(inner, node);
            });
        }
    }

    fn visit_trait_item_fn(&mut self, node: &'ast syn::TraitItemFn) {
        if let (false, Some(body)) = (test_only(&node.attrs), &node.default) {
            self.measure(&node.sig, body);
            self.within(node.sig.ident.to_string(), |inner| {
                visit::visit_trait_item_fn(inner, node);
            });
        }
    }

    fn visit_item_impl(&mut self, node: &'ast syn::ItemImpl) {
        if !test_only(&node.attrs) {
            self.within(impl_segment(node), |inner| {
                visit::visit_item_impl(inner, node);
            });
        }
    }

    fn visit_item_trait(&mut self, node: &'ast syn::ItemTrait) {
        if !test_only(&node.attrs) {
            self.within(node.ident.to_string(), |inner| {
                visit::visit_item_trait(inner, node);
            });
        }
    }

    fn visit_item_mod(&mut self, node: &'ast syn::ItemMod) {
        if !test_only(&node.attrs) {
            self.within(node.ident.to_string(), |inner| {
                visit::visit_item_mod(inner, node);
            });
        }
    }
}

/// `Type` for an inherent impl, `<Type as Trait>` for a trait impl, so two
/// trait impls of one type do not share their methods' names.
fn impl_segment(node: &syn::ItemImpl) -> String {
    let self_type = type_name(&node.self_ty);
    match &node.trait_ {
        Some((trait_path, _)) => format!("<{self_type} as {}>", last_segment(trait_path)),
        None => self_type,
    }
}

/// The last path segment of `ty`, behind any references. A type with no
/// path, such as a tuple, reads as `_`.
fn type_name(ty: &syn::Type) -> String {
    match ty {
        syn::Type::Path(type_path) => last_segment(&type_path.path),
        syn::Type::Reference(reference) => type_name(&reference.elem),
        _ => "_".to_owned(),
    }
}

fn last_segment(path: &syn::Path) -> String {
    path.segments
        .last()
        .expect("a parsed path has a segment")
        .ident
        .to_string()
}

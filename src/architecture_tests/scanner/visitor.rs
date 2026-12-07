//! The syntax walk that finds forbidden paths, method calls and literals in
//! production code.

use std::collections::BTreeSet;
use std::path::Path;
use syn::parse::discouraged::Speculative;
use syn::parse::{ParseStream, Parser};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};

use super::cfg::{test_only, visit_production};
use super::files::{file_module, read_source, source_files};
use super::forbidden::Forbidden;

struct BoundaryVisitor<'a> {
    forbidden: &'a [Forbidden<'a>],
    /// The module being walked, as the segments that follow `crate::`.
    module: Vec<String>,
    /// The names of the macros whose arguments are being walked, outermost
    /// first.
    macros: Vec<String>,
    lines: BTreeSet<usize>,
}

impl<'a> BoundaryVisitor<'a> {
    /// The rules that apply inside the macros being walked.
    fn active(&self) -> impl Iterator<Item = Forbidden<'a>> + '_ {
        self.forbidden
            .iter()
            .filter_map(|forbidden| forbidden.at_site(&self.macros))
    }

    fn resolve(&self, segments: &[String]) -> Vec<String> {
        resolve_relative(&self.module, segments)
    }

    fn check_macro_tokens(&mut self, tokens: proc_macro2::TokenStream) {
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
            let scan = |input: ParseStream<'_>| self.scan_macro_dsl(input);
            scan.parse2(tokens).expect("token stream can be traversed");
        }
    }

    /// Walk macro tokens that are not Rust. Paths are recovered with syn's
    /// grammar, and a one-segment path called right after a method dot
    /// counts as a method call. A string literal is checked by value. Other
    /// literals stay opaque and groups keep their spans.
    fn scan_macro_dsl(&mut self, input: ParseStream<'_>) -> syn::Result<()> {
        let mut last: Option<proc_macro2::TokenTree> = None;
        let mut before_last = None;
        while !input.is_empty() {
            let fork = input.fork();
            if let Ok(path) = fork.parse::<syn::Path>() {
                input.advance_to(&fork);
                let after_method_dot = last
                    .as_ref()
                    .is_some_and(|dot| is_method_dot(before_last.as_ref(), dot));
                if after_method_dot && path.segments.len() == 1 && input.peek(syn::token::Paren) {
                    let args = match input.fork().parse::<proc_macro2::TokenTree>()? {
                        proc_macro2::TokenTree::Group(group) => argument_count(group.stream()),
                        _ => None,
                    };
                    self.check_method(&path.segments[0].ident, args);
                }
                self.visit_path(&path);
                (last, before_last) = (None, None);
            } else {
                let token: proc_macro2::TokenTree = input.parse()?;
                if let proc_macro2::TokenTree::Literal(literal) = &token {
                    self.note_string_literal(literal);
                }
                if let proc_macro2::TokenTree::Group(group) = &token {
                    self.check_macro_tokens(group.stream());
                }
                before_last = last.replace(token);
            }
        }
        Ok(())
    }

    fn note_string_literal(&mut self, literal: &proc_macro2::Literal) {
        let stream = std::iter::once(proc_macro2::TokenTree::Literal(literal.clone())).collect();
        let Ok(text) = syn::parse2::<syn::LitStr>(stream) else {
            return;
        };
        self.note_literal_value(&text.value(), text.span().start().line);
    }

    fn note_literal_value(&mut self, value: &str, line: usize) {
        if self
            .active()
            .any(|forbidden| forbidden.matches_literal(value))
        {
            self.lines.insert(line);
        }
    }

    fn check_path(&mut self, segments: &[String], span: proc_macro2::Span) {
        if self.active().any(|forbidden| forbidden.matches(segments)) {
            self.lines.insert(span.start().line);
        }
    }

    fn check_method(&mut self, method: &proc_macro2::Ident, args: Option<usize>) {
        let name = method.to_string();
        if self
            .active()
            .any(|forbidden| forbidden.matches_method(&name, args))
        {
            self.lines.insert(method.span().start().line);
        }
    }

    fn check_import(&mut self, tree: &syn::UseTree) {
        for (path, span, glob) in imported_paths(tree) {
            let resolved = self.resolve(&path);
            let suffixes = fs_glob_suffixes(glob, &resolved, self.active());
            self.check_path(&resolved, span);
            for segments in suffixes {
                self.check_path(&segments, span);
            }
        }
    }
}

impl<'ast> Visit<'ast> for BoundaryVisitor<'_> {
    visit_production! {
        visit_file(File),
        visit_item_const(ItemConst), visit_item_enum(ItemEnum),
        visit_item_fn(ItemFn), visit_item_foreign_mod(ItemForeignMod),
        visit_item_impl(ItemImpl), visit_item_macro(ItemMacro),
        visit_item_static(ItemStatic),
        visit_item_struct(ItemStruct), visit_item_trait(ItemTrait),
        visit_item_trait_alias(ItemTraitAlias), visit_item_type(ItemType),
        visit_item_union(ItemUnion),
        visit_impl_item_const(ImplItemConst), visit_impl_item_fn(ImplItemFn),
        visit_impl_item_macro(ImplItemMacro), visit_impl_item_type(ImplItemType),
        visit_trait_item_const(TraitItemConst), visit_trait_item_fn(TraitItemFn),
        visit_trait_item_macro(TraitItemMacro), visit_trait_item_type(TraitItemType),
        visit_foreign_item_fn(ForeignItemFn), visit_foreign_item_macro(ForeignItemMacro),
        visit_foreign_item_static(ForeignItemStatic), visit_foreign_item_type(ForeignItemType),
        visit_field(Field), visit_variant(Variant), visit_arm(Arm),
        visit_local(Local), visit_stmt_macro(StmtMacro), visit_field_value(FieldValue),
        visit_expr_array(ExprArray),
        visit_expr_assign(ExprAssign),
        visit_expr_async(ExprAsync),
        visit_expr_await(ExprAwait),
        visit_expr_binary(ExprBinary),
        visit_expr_block(ExprBlock),
        visit_expr_break(ExprBreak),
        visit_expr_call(ExprCall),
        visit_expr_cast(ExprCast),
        visit_expr_closure(ExprClosure),
        visit_expr_const(ExprConst),
        visit_expr_continue(ExprContinue),
        visit_expr_field(ExprField),
        visit_expr_for_loop(ExprForLoop),
        visit_expr_group(ExprGroup),
        visit_expr_if(ExprIf),
        visit_expr_index(ExprIndex),
        visit_expr_infer(ExprInfer),
        visit_expr_let(ExprLet),
        visit_expr_lit(ExprLit),
        visit_expr_loop(ExprLoop),
        visit_expr_macro(ExprMacro),
        visit_expr_match(ExprMatch),
        visit_expr_paren(ExprParen),
        visit_expr_path(ExprPath),
        visit_expr_range(ExprRange),
        visit_expr_raw_addr(ExprRawAddr),
        visit_expr_reference(ExprReference),
        visit_expr_repeat(ExprRepeat),
        visit_expr_return(ExprReturn),
        visit_expr_struct(ExprStruct),
        visit_expr_try(ExprTry),
        visit_expr_try_block(ExprTryBlock),
        visit_expr_tuple(ExprTuple),
        visit_expr_unary(ExprUnary),
        visit_expr_unsafe(ExprUnsafe),
        visit_expr_while(ExprWhile),
        visit_expr_yield(ExprYield),
    }

    fn visit_item_mod(&mut self, node: &'ast syn::ItemMod) {
        if !test_only(&node.attrs) {
            self.module.push(node.ident.to_string());
            visit::visit_item_mod(self, node);
            self.module.pop();
        }
    }

    fn visit_expr_method_call(&mut self, node: &'ast syn::ExprMethodCall) {
        if test_only(&node.attrs) {
            return;
        }
        self.check_method(&node.method, Some(node.args.len()));
        visit::visit_expr_method_call(self, node);
    }

    fn visit_item_use(&mut self, node: &'ast syn::ItemUse) {
        if !test_only(&node.attrs) {
            self.check_import(&node.tree);
        }
    }

    fn visit_item_extern_crate(&mut self, node: &'ast syn::ItemExternCrate) {
        if !test_only(&node.attrs) {
            self.check_path(&[node.ident.to_string()], node.ident.span());
        }
    }

    fn visit_path(&mut self, path: &'ast syn::Path) {
        let segments: Vec<_> = path.segments.iter().map(|s| s.ident.to_string()).collect();
        // A lone `self` is a receiver and a lone `super` a visibility; only a
        // longer path names an item through its module.
        let segments = if segments.len() > 1 {
            self.resolve(&segments)
        } else {
            segments
        };
        self.check_path(&segments, path.span());
        visit::visit_path(self, path);
    }

    fn visit_lit_str(&mut self, literal: &'ast syn::LitStr) {
        self.note_literal_value(&literal.value(), literal.span().start().line);
    }

    fn visit_macro(&mut self, node: &'ast syn::Macro) {
        self.visit_path(&node.path);
        let name = node
            .path
            .segments
            .last()
            .map(|segment| segment.ident.to_string())
            .unwrap_or_default();
        self.macros.push(name);
        self.check_macro_tokens(node.tokens.clone());
        self.macros.pop();
    }
}

/// Every path a `use` tree imports, with the span of its last name, as
/// written: groups expanded, a trailing `self` folded into its parent, a
/// rename kept under its original name and a glob ending at its parent.
/// The bool is true only for a glob.
pub(super) fn imported_paths(tree: &syn::UseTree) -> Vec<(Vec<String>, proc_macro2::Span, bool)> {
    let mut paths = Vec::new();
    collect_imports(Vec::new(), tree, &mut paths);
    paths
}

fn collect_imports(
    mut prefix: Vec<String>,
    tree: &syn::UseTree,
    paths: &mut Vec<(Vec<String>, proc_macro2::Span, bool)>,
) {
    match tree {
        syn::UseTree::Path(path) => {
            prefix.push(path.ident.to_string());
            collect_imports(prefix, &path.tree, paths);
        }
        syn::UseTree::Group(group) => {
            for branch in &group.items {
                collect_imports(prefix.clone(), branch, paths);
            }
        }
        syn::UseTree::Name(name) => {
            if name.ident != "self" {
                prefix.push(name.ident.to_string());
            }
            paths.push((prefix, name.ident.span(), false));
        }
        syn::UseTree::Rename(rename) => {
            if rename.ident != "self" {
                prefix.push(rename.ident.to_string());
            }
            paths.push((prefix, rename.ident.span(), false));
        }
        syn::UseTree::Glob(glob) => paths.push((prefix, glob.star_token.span, true)),
    }
}

/// `std::fs::*` and `tokio::fs::*` name every `fs::` suffix the active rules
/// already refuse on a qualified path. Other globs, and a non-glob `use`,
/// contribute nothing here.
fn fs_glob_suffixes<'a>(
    glob: bool,
    path: &[String],
    active: impl Iterator<Item = Forbidden<'a>>,
) -> Vec<Vec<String>> {
    if !glob || !is_fs_module(path) {
        return Vec::new();
    }
    active
        .filter_map(|forbidden| match forbidden {
            Forbidden::PathSuffix(suffix) if suffix.starts_with("fs::") => {
                Some(suffix.split("::").map(str::to_string).collect())
            }
            _ => None,
        })
        .collect()
}

fn is_fs_module(path: &[String]) -> bool {
    path_is(path, &["std", "fs"]) || path_is(path, &["tokio", "fs"])
}

fn path_is(path: &[String], expected: &[&str]) -> bool {
    path.len() == expected.len() && path.iter().zip(expected).all(|(got, want)| got == want)
}

/// Rewrite a leading `self::` or `super::` in a path written inside
/// `module` as the `crate::` path it names.
///
/// Any other path is returned unchanged: it is already absolute, or it
/// starts at a name the scanner cannot resolve (an import or a crate).
pub(super) fn resolve_relative(module: &[String], segments: &[String]) -> Vec<String> {
    let relative = segments
        .iter()
        .take_while(|segment| *segment == "self" || *segment == "super")
        .count();
    if relative == 0 {
        return segments.to_vec();
    }
    let parents = segments[..relative]
        .iter()
        .filter(|segment| *segment == "super")
        .count();
    let depth = module.len().saturating_sub(parents);
    std::iter::once("crate".to_string())
        .chain(module[..depth].iter().cloned())
        .chain(segments[relative..].iter().cloned())
        .collect()
}

/// The arguments in a method call's parenthesized `tokens`, or `None` when
/// they are not a comma-separated list of Rust expressions.
fn argument_count(tokens: proc_macro2::TokenStream) -> Option<usize> {
    syn::punctuated::Punctuated::<syn::Expr, syn::Token![,]>::parse_terminated
        .parse2(tokens)
        .ok()
        .map(|args| args.len())
}

/// Whether `token` is the `.` before a method name. The second dot of `..`
/// is a lone `.` too, so a `.` joined to the `before` token is a range.
fn is_method_dot(before: Option<&proc_macro2::TokenTree>, token: &proc_macro2::TokenTree) -> bool {
    let is_dot = |token: &proc_macro2::TokenTree, spacing: proc_macro2::Spacing| {
        matches!(token, proc_macro2::TokenTree::Punct(punct)
            if punct.as_char() == '.' && punct.spacing() == spacing)
    };
    is_dot(token, proc_macro2::Spacing::Alone)
        && !before.is_some_and(|before| is_dot(before, proc_macro2::Spacing::Joint))
}

/// Report the lines of a crate root's `source` that name a forbidden term.
pub(in crate::architecture_tests) fn source_violations(
    source: &str,
    forbidden: &[Forbidden<'_>],
) -> Vec<(usize, String)> {
    source_violations_in(Path::new("lib.rs"), source, forbidden)
}

/// Report the lines of `source` that name a forbidden term, resolving its
/// `self::` and `super::` paths against `file`, relative to `src/`.
pub(in crate::architecture_tests) fn source_violations_in(
    file: &Path,
    source: &str,
    forbidden: &[Forbidden<'_>],
) -> Vec<(usize, String)> {
    let syntax = syn::parse_file(source).expect("architecture scanner requires valid Rust");
    let mut visitor = BoundaryVisitor {
        forbidden,
        module: file_module(file),
        macros: Vec::new(),
        lines: BTreeSet::new(),
    };
    visitor.visit_file(&syntax);
    source
        .lines()
        .enumerate()
        .filter(|(index, _)| visitor.lines.contains(&(index + 1)))
        .map(|(index, line)| (index + 1, line.to_string()))
        .collect()
}

/// Report every production line under `scope` that names a forbidden term.
///
/// `scope` is a path prefix relative to `src/`; an empty prefix means the
/// whole crate. `exempt_prefixes` are path prefixes, also relative to
/// `src/`, for the gateway files a boundary is allowed to name. An exact
/// file matches itself. `Path::starts_with` uses whole components, so
/// `inventory.rs` is not covered by the prefix `inventory`.
pub(in crate::architecture_tests) fn violations(
    scope: &str,
    forbidden: &[Forbidden<'_>],
    exempt_prefixes: &[&str],
) -> Vec<String> {
    source_files()
        .into_iter()
        .filter(|path| path.starts_with(scope))
        .filter(|path| {
            !exempt_prefixes
                .iter()
                .any(|prefix| path.starts_with(prefix))
        })
        .flat_map(|path| {
            let source = read_source(&path);
            source_violations_in(&path, &source, forbidden)
                .into_iter()
                .map(|(number, line)| format!("  {}:{}: {}", path.display(), number, line.trim()))
                .collect::<Vec<_>>()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::source_violations;
    use crate::architecture_tests::scanner::Forbidden;

    fn lines(source: &str, forbidden: &[Forbidden<'_>]) -> Vec<usize> {
        source_violations(source, forbidden)
            .into_iter()
            .map(|(line, _)| line)
            .collect()
    }

    #[test]
    fn fs_glob_imports_match_the_same_suffixes_as_a_qualified_path() {
        let reads = [
            Forbidden::PathSuffix("fs::read"),
            Forbidden::PathSuffix("fs::read_to_string"),
        ];
        let writes = [
            Forbidden::PathSuffix("fs::write"),
            Forbidden::PathSuffix("fs::rename"),
            Forbidden::PathSuffix("fs::copy"),
            Forbidden::PathSuffix("fs::remove_dir_all"),
        ];
        for source in [
            "use std::fs::*;\n",
            "use tokio::fs::*;\n",
            "use std::{fs::*};\n",
        ] {
            assert_eq!(lines(source, &reads), vec![1], "{source}");
            assert_eq!(lines(source, &writes), vec![1], "{source}");
        }
        assert_eq!(lines("use std::fs::read;\n", &reads), vec![1]);
        for source in [
            "use std::fs;\n",
            "use std::path::*;\n",
            "use std::os::unix::fs::OpenOptionsExt;\n",
        ] {
            assert!(lines(source, &reads).is_empty(), "{source}");
            assert!(lines(source, &writes).is_empty(), "{source}");
        }
        assert!(lines(
            "use std::fs::*;\n",
            &[Forbidden::PathSuffix("File::create")]
        )
        .is_empty());
    }
}

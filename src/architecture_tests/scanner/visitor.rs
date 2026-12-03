//! The syntax walk that finds forbidden paths and literals in production code.

use std::collections::BTreeSet;
use syn::parse::discouraged::Speculative;
use syn::parse::{ParseStream, Parser};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};

use super::cfg::{test_only, visit_production};
use super::files::{read_source, source_files};
use super::forbidden::Forbidden;

struct BoundaryVisitor<'a> {
    forbidden: &'a [Forbidden<'a>],
    lines: BTreeSet<usize>,
}

impl BoundaryVisitor<'_> {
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
            // Macro DSLs are not Rust expressions. Recover only paths using
            // syn's grammar; literals stay opaque and groups retain spans.
            let scan = |input: ParseStream<'_>| {
                while !input.is_empty() {
                    let fork = input.fork();
                    if let Ok(path) = fork.parse::<syn::Path>() {
                        input.advance_to(&fork);
                        self.visit_path(&path);
                    } else if let proc_macro2::TokenTree::Group(group) = input.parse()? {
                        self.check_macro_tokens(group.stream());
                    }
                }
                Ok(())
            };
            scan.parse2(tokens).expect("token stream can be traversed");
        }
    }

    fn check_path(&mut self, segments: &[String], span: proc_macro2::Span) {
        if self
            .forbidden
            .iter()
            .any(|forbidden| forbidden.matches(segments))
        {
            self.lines.insert(span.start().line);
        }
    }

    fn check_import(&mut self, prefix: Vec<String>, tree: &syn::UseTree) {
        let mut prefix = prefix;
        match tree {
            syn::UseTree::Path(path) => {
                prefix.push(path.ident.to_string());
                self.check_import(prefix, &path.tree);
            }
            syn::UseTree::Group(group) => {
                for branch in &group.items {
                    self.check_import(prefix.clone(), branch);
                }
            }
            syn::UseTree::Name(name) => {
                if name.ident != "self" {
                    prefix.push(name.ident.to_string());
                }
                self.check_path(&prefix, name.ident.span());
            }
            syn::UseTree::Rename(rename) => {
                if rename.ident != "self" {
                    prefix.push(rename.ident.to_string());
                }
                self.check_path(&prefix, rename.ident.span());
            }
            syn::UseTree::Glob(glob) => self.check_path(&prefix, glob.star_token.span),
        }
    }
}

impl<'ast> Visit<'ast> for BoundaryVisitor<'_> {
    visit_production! {
        visit_file(File),
        visit_item_const(ItemConst), visit_item_enum(ItemEnum),
        visit_item_fn(ItemFn), visit_item_foreign_mod(ItemForeignMod),
        visit_item_impl(ItemImpl), visit_item_macro(ItemMacro),
        visit_item_mod(ItemMod), visit_item_static(ItemStatic),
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
        visit_expr_method_call(ExprMethodCall),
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

    fn visit_item_use(&mut self, node: &'ast syn::ItemUse) {
        if !test_only(&node.attrs) {
            self.check_import(Vec::new(), &node.tree);
        }
    }

    fn visit_item_extern_crate(&mut self, node: &'ast syn::ItemExternCrate) {
        if !test_only(&node.attrs) {
            self.check_path(&[node.ident.to_string()], node.ident.span());
        }
    }

    fn visit_path(&mut self, path: &'ast syn::Path) {
        let segments: Vec<_> = path.segments.iter().map(|s| s.ident.to_string()).collect();
        self.check_path(&segments, path.span());
        visit::visit_path(self, path);
    }

    fn visit_lit_str(&mut self, literal: &'ast syn::LitStr) {
        let value = literal.value();
        if self
            .forbidden
            .iter()
            .any(|forbidden| forbidden.matches_literal(&value))
        {
            self.lines.insert(literal.span().start().line);
        }
    }

    fn visit_macro(&mut self, node: &'ast syn::Macro) {
        self.visit_path(&node.path);
        self.check_macro_tokens(node.tokens.clone());
    }
}

pub(in crate::architecture_tests) fn source_violations(
    source: &str,
    forbidden: &[Forbidden<'_>],
) -> Vec<(usize, String)> {
    let syntax = syn::parse_file(source).expect("architecture scanner requires valid Rust");
    let mut visitor = BoundaryVisitor {
        forbidden,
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
            source_violations(&source, forbidden)
                .into_iter()
                .map(|(number, line)| format!("  {}:{}: {}", path.display(), number, line.trim()))
                .collect::<Vec<_>>()
        })
        .collect()
}

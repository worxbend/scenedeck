//! Signatures visible outside `src/obs/`.
//!
//! A signature the rest of the crate can call names no `obws` type, and a
//! `Result` on it uses `AppError` or `ObsRequestError`.

use std::collections::BTreeSet;
use std::path::Path;

use syn::spanned::Spanned;
use syn::visit::{self, Visit};

use crate::architecture_tests::scanner::{file_module, source_files, src_root, test_only};

/// One signature the adapter must not publish.
struct Offence {
    line: usize,
    reason: &'static str,
}

/// Functions visible outside `src/obs/` name no `obws` type, and their
/// `Result` errors are `AppError` or `ObsRequestError`.
///
/// `AppError` is the error the rest of the crate already matches;
/// `AppError::Obs` carries `ObsRequestError`. A `Result<_, String>` or an
/// `obws` error would drop that cause or leak the protocol crate. Items
/// visible only inside `obs` (`pub(super)`, `pub(in crate::obs)`, private)
/// may still name `obws`.
#[test]
fn obs_public_signatures_name_no_obws_type() {
    let offenders = adapter_signature_offenders();

    assert!(
        offenders.is_empty(),
        "Map obws types inside src/obs/ and return a domain value with \
         AppError or ObsRequestError:\n{}",
        offenders.join("\n")
    );
}

#[test]
fn a_pub_fn_returning_an_obws_type_fails_the_rule() {
    let inside = &["obs", "client"];
    for source in [
        "pub fn shot() -> obws::responses::Scenes {}",
        "pub(crate) fn shot() -> obws::Client {}",
        "use obws::Client;\npub(crate) fn shot() -> Client {}",
        "pub(crate) fn take(stream: obws::events::EventStream) {}",
        "pub(crate) fn load() -> Result<(), String> {}",
        "pub fn load() -> Result<(), obws::error::Error> {}",
        "pub(crate) use obws::Client;",
        "pub(crate) use mapper::map_event;",
        "pub(crate) struct Shot { pub(crate) raw: obws::Client }",
        "pub(crate) struct Shot { pub(crate) failed: Result<(), String> }",
        "pub(crate) enum Shot { Raw(obws::Client) }",
        "pub(crate) enum Shot { Failed(Result<(), String>) }",
        "use obws::responses as scenes;\npub(crate) fn list() -> scenes::List {}",
        "use obws as protocol;\npub(crate) fn open() -> protocol {}",
        "pub(in crate::controller) fn shot() -> obws::Client {}",
        "pub(crate) fn load() -> impl Future<Output = Result<(), String>> {}",
        "pub(crate) fn load() -> fn() -> Result<(), String> { unimplemented!() }",
        "pub(crate) fn load() -> &(dyn Future<Output = Result<(), String>>) { unimplemented!() }",
        "pub(crate) fn load() -> std::io::Result<()> { unimplemented!() }",
        "pub(crate) const FAILED: Result<(), String> = Ok(());",
        "pub(crate) static FAILED: Result<(), String> = Ok(());",
    ] {
        assert!(
            !signature_offences(inside, source).is_empty(),
            "rule missed {source}"
        );
    }
    for source in [
        "pub(in crate::obs) fn shot() -> obws::Client { unimplemented!() }",
        "pub(super) fn shot(error: obws::error::Error) {}",
        "fn shot() -> obws::Client { unimplemented!() }",
        "pub(crate) fn load() -> Result<(), AppError> { unimplemented!() }",
        "pub(crate) fn load() -> Result<(), ObsRequestError> { unimplemented!() }",
        "pub(crate) fn load() -> Result<(), crate::infra::error::AppError> { unimplemented!() }",
        "pub(crate) struct Shot { raw: obws::Client }",
        "pub(crate) struct Shot { failed: Result<(), String> }",
        "pub(crate) struct Shot { pub(crate) failed: Result<(), AppError> }",
        "enum Shot { Raw(obws::Client) }",
        "use obws::Client;\npub(in crate::obs) fn shot() -> Client { unimplemented!() }",
        "#[cfg(test)]\npub(crate) fn shot() -> obws::Client {}",
        "pub(crate) fn label() -> String { unimplemented!() }",
        "pub(crate) async fn stats(&self) -> (Result<u8, AppError>, Result<u8, AppError>) {}",
        "pub(crate) fn load() -> impl Future<Output = Result<(), AppError>> {}",
        "pub(crate) fn load() -> fn() -> Result<(), AppError> { unimplemented!() }",
        "pub(crate) const LOADED: Result<(), AppError> = Ok(());",
        "const FAILED: Result<(), String> = Ok(());",
    ] {
        assert!(
            signature_offences(inside, source).is_empty(),
            "rule flagged {source}"
        );
    }
    let root = signature_offences(&["obs"], "pub(super) fn shot() -> obws::Client {}");
    assert!(
        !root.is_empty(),
        "pub(super) in obs/mod.rs is crate-visible"
    );
}

fn signature_offences(module: &[&str], source: &str) -> Vec<Offence> {
    let module: Vec<String> = module
        .iter()
        .map(|segment| (*segment).to_string())
        .collect();
    let mut offences = Vec::new();
    check_items(&module, &parse_items(source), &mut offences);
    offences
}

fn adapter_signature_offenders() -> Vec<String> {
    source_files()
        .into_iter()
        .filter(|path| path.starts_with("obs"))
        .flat_map(|path| {
            let source = std::fs::read_to_string(src_root().join(&path))
                .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
            let mut offences = Vec::new();
            check_items(&file_module(&path), &parse_items(&source), &mut offences);
            offences
                .into_iter()
                .map(|offence| format_offence(&path, &source, offence))
                .collect::<Vec<_>>()
        })
        .collect()
}

fn format_offence(path: &Path, source: &str, offence: Offence) -> String {
    let text = source
        .lines()
        .nth(offence.line.saturating_sub(1))
        .unwrap_or("");
    format!(
        "  {}:{}: {} ({})",
        path.display(),
        offence.line,
        text.trim(),
        offence.reason
    )
}

fn parse_items(source: &str) -> Vec<syn::Item> {
    syn::parse_file(source)
        .expect("architecture scanner requires valid Rust")
        .items
}

fn check_items(module: &[String], items: &[syn::Item], offences: &mut Vec<Offence>) {
    let imported = obws_names_bound(items);
    for item in items {
        check_item(module, item, &imported, offences);
    }
}

fn check_item(
    module: &[String],
    item: &syn::Item,
    imported: &BTreeSet<String>,
    offences: &mut Vec<Offence>,
) {
    match item {
        syn::Item::Mod(item) => check_mod(module, item, offences),
        syn::Item::Use(item) => check_use(module, item, offences),
        syn::Item::Fn(item) => check_fn(module, item, imported, offences),
        syn::Item::Impl(item) => check_impl(module, item, imported, offences),
        syn::Item::Trait(item) => check_trait(module, item, imported, offences),
        syn::Item::Struct(item) => check_struct(module, item, imported, offences),
        syn::Item::Enum(item) => check_enum(module, item, imported, offences),
        syn::Item::Type(item) => check_type_alias(module, item, imported, offences),
        syn::Item::Const(item) => {
            check_const(module, &item.attrs, &item.vis, &item.ty, imported, offences);
        }
        syn::Item::Static(item) => {
            check_const(module, &item.attrs, &item.vis, &item.ty, imported, offences);
        }
        _ => {}
    }
}

fn check_mod(module: &[String], item: &syn::ItemMod, offences: &mut Vec<Offence>) {
    if test_only(&item.attrs) {
        return;
    }
    let Some((_, nested)) = &item.content else {
        return;
    };
    let mut child = module.to_vec();
    child.push(item.ident.to_string());
    check_items(&child, nested, offences);
}

fn check_use(module: &[String], item: &syn::ItemUse, offences: &mut Vec<Offence>) {
    if test_only(&item.attrs) || !visible_outside_obs(&item.vis, module) {
        return;
    }
    if use_publishes_protocol(&item.tree) {
        offences.push(Offence {
            line: item.span().start().line,
            reason: "re-exports obws or the mapper",
        });
    }
}

fn check_fn(
    module: &[String],
    item: &syn::ItemFn,
    imported: &BTreeSet<String>,
    offences: &mut Vec<Offence>,
) {
    if test_only(&item.attrs) || !visible_outside_obs(&item.vis, module) {
        return;
    }
    check_signature(&item.sig, imported, offences);
}

fn check_impl(
    module: &[String],
    item: &syn::ItemImpl,
    imported: &BTreeSet<String>,
    offences: &mut Vec<Offence>,
) {
    if test_only(&item.attrs) || item.trait_.is_some() {
        return;
    }
    for impl_item in &item.items {
        let syn::ImplItem::Fn(method) = impl_item else {
            continue;
        };
        if test_only(&method.attrs) || !visible_outside_obs(&method.vis, module) {
            continue;
        }
        check_signature(&method.sig, imported, offences);
    }
}

fn check_trait(
    module: &[String],
    item: &syn::ItemTrait,
    imported: &BTreeSet<String>,
    offences: &mut Vec<Offence>,
) {
    if test_only(&item.attrs) || !visible_outside_obs(&item.vis, module) {
        return;
    }
    for trait_item in &item.items {
        let syn::TraitItem::Fn(method) = trait_item else {
            continue;
        };
        if test_only(&method.attrs) {
            continue;
        }
        check_signature(&method.sig, imported, offences);
    }
}

fn check_struct(
    module: &[String],
    item: &syn::ItemStruct,
    imported: &BTreeSet<String>,
    offences: &mut Vec<Offence>,
) {
    if test_only(&item.attrs) {
        return;
    }
    for field in &item.fields {
        if visible_outside_obs(&field.vis, module) {
            note_obws_type(&field.ty, imported, offences);
            note_result_errors(&field.ty, offences);
        }
    }
}

fn check_enum(
    module: &[String],
    item: &syn::ItemEnum,
    imported: &BTreeSet<String>,
    offences: &mut Vec<Offence>,
) {
    if test_only(&item.attrs) || !visible_outside_obs(&item.vis, module) {
        return;
    }
    for variant in &item.variants {
        for field in &variant.fields {
            note_obws_type(&field.ty, imported, offences);
            note_result_errors(&field.ty, offences);
        }
    }
}
fn check_type_alias(
    module: &[String],
    item: &syn::ItemType,
    imported: &BTreeSet<String>,
    offences: &mut Vec<Offence>,
) {
    if test_only(&item.attrs) || !visible_outside_obs(&item.vis, module) {
        return;
    }
    note_obws_type(&item.ty, imported, offences);
    note_result_errors(&item.ty, offences);
}
fn check_const(
    module: &[String],
    attrs: &[syn::Attribute],
    vis: &syn::Visibility,
    ty: &syn::Type,
    imported: &BTreeSet<String>,
    offences: &mut Vec<Offence>,
) {
    if test_only(attrs) || !visible_outside_obs(vis, module) {
        return;
    }
    note_obws_type(ty, imported, offences);
    note_result_errors(ty, offences);
}
fn check_signature(sig: &syn::Signature, imported: &BTreeSet<String>, offences: &mut Vec<Offence>) {
    if signature_names_obws(sig, imported) {
        offences.push(Offence {
            line: sig.ident.span().start().line,
            reason: "signature names an obws type",
        });
    }
    if let syn::ReturnType::Type(_, ty) = &sig.output {
        note_result_errors(ty, offences);
    }
}
fn note_obws_type(ty: &syn::Type, imported: &BTreeSet<String>, offences: &mut Vec<Offence>) {
    if type_names_obws(ty, imported) {
        offences.push(Offence {
            line: ty.span().start().line,
            reason: "signature names an obws type",
        });
    }
}
fn note_result_errors(ty: &syn::Type, offences: &mut Vec<Offence>) {
    let mut errors = Vec::new();
    collect_result_errors(ty, &mut errors);
    for error in errors {
        if !error_type_is_allowed(error) {
            offences.push(Offence {
                line: error.span().start().line,
                reason: "Result error is not AppError or ObsRequestError",
            });
        }
    }
}
fn signature_names_obws(sig: &syn::Signature, imported: &BTreeSet<String>) -> bool {
    let mut finder = ObwsNamed {
        imported,
        named: false,
    };
    finder.visit_signature(sig);
    finder.named
}
fn type_names_obws(ty: &syn::Type, imported: &BTreeSet<String>) -> bool {
    let mut finder = ObwsNamed {
        imported,
        named: false,
    };
    finder.visit_type(ty);
    finder.named
}
/// `obws` path, or a name bound by `use obws::…` in this module.
///
/// shortcut: a private alias (`type Client = obws::Client`) is not followed,
/// follow it when a public signature returns one.
struct ObwsNamed<'a> {
    imported: &'a BTreeSet<String>,
    named: bool,
}
impl Visit<'_> for ObwsNamed<'_> {
    fn visit_path(&mut self, path: &syn::Path) {
        if path_names_obws(path, self.imported) {
            self.named = true;
        }
        visit::visit_path(self, path);
    }
}
fn path_names_obws(path: &syn::Path, imported: &BTreeSet<String>) -> bool {
    path.segments.iter().any(|segment| segment.ident == "obws")
        || path
            .segments
            .first()
            .is_some_and(|first| imported.contains(&first.ident.to_string()))
}
fn obws_names_bound(items: &[syn::Item]) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for item in items {
        let syn::Item::Use(item) = item else {
            continue;
        };
        if test_only(&item.attrs) {
            continue;
        }
        bind_outer_obws_names(&item.tree, &mut names);
    }
    names
}
/// Names bound before the path has entered the `obws` crate, including a
/// rename of the crate itself (`use obws as protocol`).
fn bind_outer_obws_names(tree: &syn::UseTree, names: &mut BTreeSet<String>) {
    match tree {
        syn::UseTree::Path(path) if path.ident == "obws" => {
            bind_names_under_obws(&path.tree, names);
        }
        syn::UseTree::Path(path) => bind_outer_obws_names(&path.tree, names),
        syn::UseTree::Group(group) => {
            for item in &group.items {
                bind_outer_obws_names(item, names);
            }
        }
        syn::UseTree::Rename(rename) if rename.ident == "obws" => {
            names.insert(rename.rename.to_string());
        }
        syn::UseTree::Name(_) | syn::UseTree::Rename(_) | syn::UseTree::Glob(_) => {}
    }
}
/// Names already under `obws`, including `use obws::responses as scenes`.
fn bind_names_under_obws(tree: &syn::UseTree, names: &mut BTreeSet<String>) {
    match tree {
        syn::UseTree::Path(path) => bind_names_under_obws(&path.tree, names),
        syn::UseTree::Group(group) => {
            for item in &group.items {
                bind_names_under_obws(item, names);
            }
        }
        syn::UseTree::Name(name) if name.ident != "self" => {
            names.insert(name.ident.to_string());
        }
        syn::UseTree::Rename(rename) => {
            names.insert(rename.rename.to_string());
        }
        syn::UseTree::Name(_) | syn::UseTree::Glob(_) => {}
    }
}
fn use_publishes_protocol(tree: &syn::UseTree) -> bool {
    match tree {
        syn::UseTree::Path(path) => {
            path.ident == "obws" || path.ident == "mapper" || use_publishes_protocol(&path.tree)
        }
        syn::UseTree::Group(group) => group.items.iter().any(use_publishes_protocol),
        syn::UseTree::Name(name) => name.ident == "obws" || name.ident == "mapper",
        syn::UseTree::Rename(rename) => rename.ident == "obws" || rename.ident == "mapper",
        syn::UseTree::Glob(_) => false,
    }
}
/// `pub` and `pub(crate)` reach the rest of the crate. So does `pub(super)`
/// on an item in `obs` itself, because its parent is the crate root.
/// `pub(in crate::obs::…)` and `pub(super)` in a child of `obs` stay inside.
fn visible_outside_obs(vis: &syn::Visibility, module: &[String]) -> bool {
    match vis {
        syn::Visibility::Public(_) => true,
        syn::Visibility::Inherited => false,
        syn::Visibility::Restricted(restricted) => visibility_scope(restricted, module)
            .first()
            .is_none_or(|segment| segment != "obs"),
    }
}
fn visibility_scope(restricted: &syn::VisRestricted, module: &[String]) -> Vec<String> {
    let segments: Vec<String> = restricted
        .path
        .segments
        .iter()
        .map(|segment| segment.ident.to_string())
        .collect();
    match segments.first().map(String::as_str) {
        Some("crate") => segments[1..].to_vec(),
        Some("super") => {
            let ups = segments
                .iter()
                .take_while(|segment| *segment == "super")
                .count();
            let depth = module.len().saturating_sub(ups);
            module[..depth]
                .iter()
                .cloned()
                .chain(segments[ups..].iter().cloned())
                .collect()
        }
        Some("self") => module
            .iter()
            .cloned()
            .chain(segments[1..].iter().cloned())
            .collect(),
        _ => Vec::new(),
    }
}
fn error_type_is_allowed(ty: &syn::Type) -> bool {
    let mut current = ty;
    loop {
        current = match current {
            syn::Type::Reference(reference) => &reference.elem,
            syn::Type::Paren(paren) => &paren.elem,
            syn::Type::Group(group) => &group.elem,
            _ => break,
        };
    }
    let syn::Type::Path(path) = current else {
        return false;
    };
    let Some(segment) = path.path.segments.last() else {
        return false;
    };
    matches!(segment.arguments, syn::PathArguments::None)
        && (segment.ident == "AppError" || segment.ident == "ObsRequestError")
}
fn collect_result_errors<'a>(ty: &'a syn::Type, errors: &mut Vec<&'a syn::Type>) {
    match ty {
        syn::Type::Path(path) => {
            if result_has_no_error_type(path) {
                errors.push(ty);
            }
            collect_segment_errors(&path.path, errors);
        }
        syn::Type::Tuple(tuple) => {
            for element in &tuple.elems {
                collect_result_errors(element, errors);
            }
        }
        syn::Type::Reference(reference) => collect_result_errors(&reference.elem, errors),
        syn::Type::Paren(paren) => collect_result_errors(&paren.elem, errors),
        syn::Type::Group(group) => collect_result_errors(&group.elem, errors),
        syn::Type::Slice(slice) => collect_result_errors(&slice.elem, errors),
        syn::Type::Array(array) => collect_result_errors(&array.elem, errors),
        syn::Type::Ptr(pointer) => collect_result_errors(&pointer.elem, errors),
        syn::Type::ImplTrait(impl_trait) => collect_bounds(&impl_trait.bounds, errors),
        syn::Type::TraitObject(trait_object) => collect_bounds(&trait_object.bounds, errors),
        syn::Type::FnPtr(function) => {
            if let syn::ReturnType::Type(_, output) = &function.output {
                collect_result_errors(output, errors);
            }
        }
        _ => {}
    }
}
fn collect_bounds<'a>(
    bounds: &'a syn::punctuated::Punctuated<syn::TypeParamBound, syn::token::Plus>,
    errors: &mut Vec<&'a syn::Type>,
) {
    for bound in bounds {
        if let syn::TypeParamBound::Trait(bound) = bound {
            collect_segment_errors(&bound.path, errors);
        }
    }
}
fn result_has_no_error_type(path: &syn::TypePath) -> bool {
    let Some(segment) = path.path.segments.last() else {
        return false;
    };
    if segment.ident != "Result" {
        return false;
    }
    let syn::PathArguments::AngleBracketed(arguments) = &segment.arguments else {
        return true;
    };
    arguments
        .args
        .iter()
        .filter(|argument| {
            matches!(
                argument,
                syn::GenericArgument::Type(_) | syn::GenericArgument::AssocType(_)
            )
        })
        .nth(1)
        .is_none()
}
fn collect_segment_errors<'a>(path: &'a syn::Path, errors: &mut Vec<&'a syn::Type>) {
    let Some(segment) = path.segments.last() else {
        return;
    };
    match &segment.arguments {
        syn::PathArguments::AngleBracketed(arguments) => {
            let mut type_args = Vec::new();
            for argument in &arguments.args {
                match argument {
                    syn::GenericArgument::Type(ty) => type_args.push(ty),
                    syn::GenericArgument::AssocType(binding) => type_args.push(&binding.ty),
                    syn::GenericArgument::Constraint(constraint) => {
                        collect_bounds(&constraint.bounds, errors);
                    }
                    _ => {}
                }
            }
            if segment.ident == "Result" {
                errors.extend(type_args.get(1).copied());
            }
            for ty in type_args {
                collect_result_errors(ty, errors);
            }
        }
        syn::PathArguments::Parenthesized(arguments) => {
            if let syn::ReturnType::Type(_, ty) = &arguments.output {
                collect_result_errors(ty, errors);
            }
        }
        syn::PathArguments::None => {}
    }
}

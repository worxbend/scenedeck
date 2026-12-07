//! `fl!` calls agree with the Fluent catalogs they read.
//!
//! The crate's `fl!` macro does not check its message id or argument names at
//! compile time. An unknown id, a call that passes nothing to a message with
//! variables, or a translation whose variables drifted from the call renders
//! broken text at runtime instead of failing the build. This rule is the check
//! for all three: the id against the English catalog, and the argument names
//! against every catalog that defines the message. It also checks the reverse:
//! every English message is named by a call or reached through the references
//! of a message a call names, so translators never maintain text nothing
//! renders. `fl!` takes only
//! literal ids, so the calls are the complete list of rendered messages. Key
//! parity between the translations and English is checked in
//! `infra::i18n::tests`.

use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::str::FromStr;

use fluent_syntax::ast;
use proc_macro2::{TokenStream, TokenTree};
use syn::parse::{Parse, ParseStream};

use super::scanner::{
    read_regular_utf8, read_source, rust_files_under, src_root, SOURCE_TEXT_LIMIT,
};

const SOURCE_LOCALE: &str = "en";
const CATALOG_FILE: &str = "scenedeck.ftl";

/// One locale's messages, keyed by message id: the variables each message's
/// value reads, and the other messages it reaches through references.
#[derive(Default)]
struct Catalog {
    variables: BTreeMap<String, BTreeSet<String>>,
    references: BTreeMap<String, BTreeSet<String>>,
}

/// The English catalog every call must name, and the translations that
/// must read the same variables wherever they define the message.
struct Catalogs {
    english: Catalog,
    translations: Vec<(String, Catalog)>,
}

impl Catalogs {
    /// Parse `(locale, .ftl text)` pairs. Every syntax error is returned,
    /// because a message after a broken entry would otherwise vanish.
    fn parse<'a>(
        sources: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Result<Self, Vec<String>> {
        let mut english = None;
        let mut translations = Vec::new();
        let mut errors = Vec::new();
        for (locale, source) in sources {
            match catalog(source) {
                Ok(catalog) if locale == SOURCE_LOCALE => english = Some(catalog),
                Ok(catalog) => translations.push((locale.to_string(), catalog)),
                Err(problems) => errors.extend(
                    problems
                        .into_iter()
                        .map(|problem| format!("  {locale}/{CATALOG_FILE}:{problem}")),
                ),
            }
        }
        match english {
            Some(english) if errors.is_empty() => Ok(Self {
                english,
                translations,
            }),
            None if errors.is_empty() => Err(vec![format!("no {SOURCE_LOCALE} catalog")]),
            _ => Err(errors),
        }
    }
}

fn catalog(source: &str) -> Result<Catalog, Vec<String>> {
    let resource = fluent_syntax::parser::parse(source).map_err(|(_, errors)| {
        errors
            .iter()
            .map(|error| format!("{}: {error}", line_of(source, error.pos.start)))
            .collect::<Vec<_>>()
    })?;
    let mut messages: BTreeMap<&str, &ast::Message<&str>> = BTreeMap::new();
    for entry in &resource.body {
        let ast::Entry::Message(message) = entry else {
            continue;
        };
        let id = message.id.name;
        if messages.insert(id, message).is_some() {
            return Err(vec![duplicate_message(source, id)]);
        }
    }
    let mut catalog = Catalog::default();
    for id in messages.keys() {
        let reads = message_reads(id, &messages);
        catalog.references.insert(id.to_string(), reads.messages);
        catalog.variables.insert(id.to_string(), reads.variables);
    }
    Ok(catalog)
}

fn line_of(source: &str, byte_offset: usize) -> usize {
    source[..byte_offset].matches('\n').count() + 1
}

fn duplicate_message(source: &str, id: &str) -> String {
    let lines: Vec<usize> = message_definition_lines(source, id).collect();
    match lines.as_slice() {
        [first, second, ..] => format!("{first}: duplicate message `{id}` also on line {second}"),
        [only] => format!("{only}: duplicate message `{id}`"),
        [] => format!("duplicate message `{id}`"),
    }
}

fn message_definition_lines<'a>(source: &'a str, id: &'a str) -> impl Iterator<Item = usize> + 'a {
    source.lines().enumerate().filter_map(move |(index, line)| {
        let rest = line.strip_prefix(id)?;
        rest.trim_start().starts_with('=').then_some(index + 1)
    })
}

/// What one message's value reads.
struct MessageReads {
    /// Variables read through selectors, function arguments and the messages
    /// it references. A referenced message is resolved with the caller's
    /// arguments, so its variables count too.
    variables: BTreeSet<String>,
    /// Every other message it reaches through references.
    messages: BTreeSet<String>,
}

fn message_reads<'a>(
    id: &'a str,
    messages: &'a BTreeMap<&'a str, &'a ast::Message<&'a str>>,
) -> MessageReads {
    let mut walker = Variables {
        messages,
        entered: BTreeSet::new(),
        names: BTreeSet::new(),
    };
    walker.message(id, None);
    MessageReads {
        messages: walker
            .entered
            .into_iter()
            .map(|(entered, _)| entered)
            .filter(|entered| *entered != id)
            .map(String::from)
            .collect(),
        variables: walker.names,
    }
}

struct Variables<'a> {
    messages: &'a BTreeMap<&'a str, &'a ast::Message<&'a str>>,
    entered: BTreeSet<(&'a str, Option<&'a str>)>,
    names: BTreeSet<String>,
}

impl<'a> Variables<'a> {
    fn message(&mut self, id: &'a str, attribute: Option<&'a str>) {
        // A reference cycle is reported by the Fluent resolver at runtime;
        // the variables read so far are all this rule needs.
        if !self.entered.insert((id, attribute)) {
            return;
        }
        // A dangling reference renders as a resolver error with no variables
        // to pass, so it adds nothing to the call's argument set.
        let Some(message) = self.messages.get(id) else {
            return;
        };
        let pattern = match attribute {
            None => message.value.as_ref(),
            Some(name) => message
                .attributes
                .iter()
                .find(|candidate| candidate.id.name == name)
                .map(|found| &found.value),
        };
        if let Some(pattern) = pattern {
            self.pattern(pattern);
        }
    }

    fn pattern(&mut self, pattern: &'a ast::Pattern<&'a str>) {
        for element in &pattern.elements {
            if let ast::PatternElement::Placeable { expression } = element {
                self.expression(expression);
            }
        }
    }

    fn expression(&mut self, expression: &'a ast::Expression<&'a str>) {
        match expression {
            ast::Expression::Select { selector, variants } => {
                self.inline(selector);
                for variant in variants {
                    self.pattern(&variant.value);
                }
            }
            ast::Expression::Inline(inline) => self.inline(inline),
        }
    }

    fn inline(&mut self, inline: &'a ast::InlineExpression<&'a str>) {
        match inline {
            ast::InlineExpression::VariableReference { id } => {
                self.names.insert(id.name.to_string());
            }
            ast::InlineExpression::FunctionReference { arguments, .. }
            | ast::InlineExpression::TermReference {
                arguments: Some(arguments),
                ..
            } => self.call_arguments(arguments),
            ast::InlineExpression::MessageReference { id, attribute } => {
                self.message(id.name, attribute.as_ref().map(|name| name.name));
            }
            ast::InlineExpression::Placeable { expression } => self.expression(expression),
            ast::InlineExpression::StringLiteral { .. }
            | ast::InlineExpression::NumberLiteral { .. }
            | ast::InlineExpression::TermReference {
                arguments: None, ..
            } => {}
        }
    }

    fn call_arguments(&mut self, arguments: &'a ast::CallArguments<&'a str>) {
        for positional in &arguments.positional {
            self.inline(positional);
        }
        for named in &arguments.named {
            self.inline(&named.value);
        }
    }
}

/// One `fl!(loader, "id", name = value, ...)` call.
struct FlCall {
    line: usize,
    id: String,
    arguments: BTreeSet<String>,
}

/// The tokens inside the delimiters of one `fl!` call.
struct FlArguments {
    id: String,
    arguments: BTreeSet<String>,
}

impl Parse for FlArguments {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        input.parse::<syn::Expr>()?;
        input.parse::<syn::Token![,]>()?;
        let id = input.parse::<syn::LitStr>()?.value();
        let mut arguments = BTreeSet::new();
        while !input.is_empty() {
            input.parse::<syn::Token![,]>()?;
            if input.is_empty() {
                break;
            }
            let name = input.parse::<syn::Ident>()?;
            input.parse::<syn::Token![=]>()?;
            input.parse::<syn::Expr>()?;
            if !arguments.insert(name.to_string()) {
                return Err(syn::Error::new(
                    name.span(),
                    format!("argument `{name}` is passed twice"),
                ));
            }
        }
        Ok(Self { id, arguments })
    }
}

/// Every `fl!` call in `source`, including calls inside other macros and
/// inside another call's arguments. A call of any other shape is an error,
/// so it cannot slip past the check.
fn fl_calls(source: &str) -> Result<Vec<FlCall>, String> {
    let tokens = TokenStream::from_str(source).map_err(|error| error.to_string())?;
    let mut calls = Vec::new();
    collect_fl_calls(tokens, &mut calls)?;
    Ok(calls)
}

fn collect_fl_calls(tokens: TokenStream, calls: &mut Vec<FlCall>) -> Result<(), String> {
    let trees: Vec<TokenTree> = tokens.into_iter().collect();
    for (index, tree) in trees.iter().enumerate() {
        let TokenTree::Group(group) = tree else {
            continue;
        };
        if matches!(&trees[..index], [.., name, bang] if names_fl_macro(name, bang)) {
            let line = group.span().start().line;
            let call = syn::parse2::<FlArguments>(group.stream()).map_err(|error| {
                format!("{line}: fl! call is not `fl!(loader, \"id\", name = value, ...)`: {error}")
            })?;
            calls.push(FlCall {
                line,
                id: call.id,
                arguments: call.arguments,
            });
        }
        collect_fl_calls(group.stream(), calls)?;
    }
    Ok(())
}

fn names_fl_macro(name: &TokenTree, bang: &TokenTree) -> bool {
    matches!(
        (name, bang),
        (TokenTree::Ident(ident), TokenTree::Punct(punct)) if ident == "fl" && punct.as_char() == '!'
    )
}

/// Each problem with one call, English first.
fn call_mismatches(call: &FlCall, catalogs: &Catalogs) -> Vec<String> {
    let Some(english) = catalogs.english.variables.get(&call.id) else {
        return vec![format!(
            "message `{}` is not in the {SOURCE_LOCALE} catalog",
            call.id
        )];
    };
    std::iter::once((SOURCE_LOCALE, english))
        .chain(
            catalogs
                .translations
                .iter()
                .filter_map(|(locale, catalog)| {
                    Some((locale.as_str(), catalog.variables.get(&call.id)?))
                }),
        )
        .filter(|(_, variables)| **variables != call.arguments)
        .map(|(locale, variables)| {
            format!(
                "{locale} message `{}` reads {variables:?} but the call passes {:?}",
                call.id, call.arguments
            )
        })
        .collect()
}

/// English messages that no call names and no named message reaches. Only
/// the references of rendered messages count, so a dead message, or a cycle
/// of them, keeps nothing alive.
fn unreferenced_messages<'a>(english: &'a Catalog, call_ids: &BTreeSet<String>) -> Vec<&'a str> {
    let reached: BTreeSet<&str> = call_ids
        .iter()
        .filter_map(|id| english.references.get(id))
        .flatten()
        .map(String::as_str)
        .collect();
    english
        .variables
        .keys()
        .map(String::as_str)
        .filter(|id| !call_ids.contains(*id) && !reached.contains(id))
        .collect()
}

/// Every problem in one source file, one line each, prefixed with `label`.
fn file_offenders(label: &str, source: &str, catalogs: &Catalogs) -> (usize, Vec<String>) {
    match fl_calls(source) {
        Ok(calls) => {
            let offenders = calls
                .iter()
                .flat_map(|call| {
                    call_mismatches(call, catalogs)
                        .into_iter()
                        .map(move |problem| format!("  {label}:{}: {problem}", call.line))
                })
                .collect();
            (calls.len(), offenders)
        }
        Err(error) => (0, vec![format!("  {label}:{error}")]),
    }
}

/// `(locale, .ftl text)` for every catalog directory under `i18n/`.
fn shipped_catalog_sources() -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("i18n");
    let canonical_root = std::fs::canonicalize(&root)
        .unwrap_or_else(|error| panic!("cannot resolve {}: {error}", root.display()));
    let entries = std::fs::read_dir(&root)
        .unwrap_or_else(|error| panic!("cannot list {}: {error}", root.display()));
    let mut seen = BTreeSet::new();
    let mut sources = Vec::new();
    for entry in entries {
        let directory = entry
            .unwrap_or_else(|error| panic!("cannot list {}: {error}", root.display()))
            .path();
        if let Some(source) = catalog_text(&directory, &canonical_root, &mut seen) {
            sources.push(source);
        }
    }
    sources.sort();
    sources
}

fn catalog_text(
    directory: &Path,
    canonical_root: &Path,
    seen: &mut BTreeSet<(u64, u64)>,
) -> Option<(String, String)> {
    let metadata = std::fs::symlink_metadata(directory)
        .unwrap_or_else(|error| panic!("cannot inspect {}: {error}", directory.display()));
    if metadata.file_type().is_symlink() || !metadata.is_dir() || !seen.insert(inode_of(&metadata))
    {
        return None;
    }
    let locale = directory
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_else(|| panic!("locale directory {} is not utf-8", directory.display()))
        .to_string();
    let path = directory.join(CATALOG_FILE);
    let file_metadata = std::fs::symlink_metadata(&path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
    if file_metadata.file_type().is_symlink() || !file_metadata.is_file() {
        return None;
    }
    if !seen.insert(inode_of(&file_metadata)) {
        return None;
    }
    let canonical = std::fs::canonicalize(&path)
        .unwrap_or_else(|error| panic!("cannot resolve {}: {error}", path.display()));
    if !canonical.starts_with(canonical_root) {
        return None;
    }
    let text = read_regular_utf8(&path, SOURCE_TEXT_LIMIT)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
    Some((locale, text))
}

fn inode_of(metadata: &std::fs::Metadata) -> (u64, u64) {
    (metadata.dev(), metadata.ino())
}

fn shipped_catalogs() -> Catalogs {
    let sources = shipped_catalog_sources();
    Catalogs::parse(
        sources
            .iter()
            .map(|(locale, text)| (locale.as_str(), text.as_str())),
    )
    .unwrap_or_else(|errors| panic!("Fluent catalogs do not parse:\n{}", errors.join("\n")))
}

/// `(path under src/, text)` for every Rust file under `src/`.
fn shipped_rust_sources() -> Vec<(String, String)> {
    rust_files_under(&src_root())
        .into_iter()
        .map(|path| {
            let source = read_source(&path);
            (path.display().to_string(), source)
        })
        .collect()
}

/// Every message a `fl!` call names exists in English, and the call passes
/// exactly the variables that message reads, in every locale that has it.
///
/// A missing argument renders as a Fluent error in the label; an extra one
/// usually means the message was edited and the call was not. Translations
/// are checked against the call, not against English, so a translation that
/// drops or adds a variable is caught even when English is right.
#[test]
fn every_fl_call_passes_exactly_the_variables_its_message_reads() {
    let catalogs = shipped_catalogs();
    let mut call_count = 0;
    let mut offenders = Vec::new();
    for (label, source) in shipped_rust_sources() {
        let (calls, problems) = file_offenders(&label, &source, &catalogs);
        call_count += calls;
        offenders.extend(problems);
    }

    assert!(call_count > 0, "found no fl! calls under src/");
    assert!(
        offenders.is_empty(),
        "fl! calls disagree with the Fluent catalogs. Fix the call or the \
         message so the argument names match the variables it reads:\n{}",
        offenders.join("\n")
    );
}

/// Every English message is named by a `fl!` call under `src/`, tests
/// included, or reached through the references of a message a call names.
/// A message nothing renders still costs a translation in every locale, and
/// its stale wording invites reuse.
#[test]
fn every_english_message_is_named_by_a_call_or_another_message() {
    let catalogs = shipped_catalogs();
    let mut call_ids = BTreeSet::new();
    for (label, source) in shipped_rust_sources() {
        let calls = fl_calls(&source).unwrap_or_else(|error| panic!("{label}:{error}"));
        call_ids.extend(calls.into_iter().map(|call| call.id));
    }

    let unused = unreferenced_messages(&catalogs.english, &call_ids);
    assert!(
        unused.is_empty(),
        "these {SOURCE_LOCALE} messages are named by no fl! call and reached by \
         no message a call names. Delete each one from every catalog under \
         i18n/, or render it with fl!:\n  {}",
        unused.join("\n  ")
    );
}

mod self_tests;

//! `fl!` calls agree with the Fluent catalogs they read.
//!
//! The crate's `fl!` macro does not check its message id or argument names at
//! compile time. An unknown id, a call that passes nothing to a message with
//! variables, or a translation whose variables drifted from the call renders
//! broken text at runtime instead of failing the build. This rule is the check
//! for all three: the id against the English catalog, and the argument names
//! against every catalog that defines the message. Key parity between the
//! translations and English is checked in `infra::i18n::tests`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::str::FromStr;

use fluent_syntax::ast;
use proc_macro2::{TokenStream, TokenTree};
use syn::parse::{Parse, ParseStream};

use super::scanner::src_root;

const SOURCE_LOCALE: &str = "en";
const CATALOG_FILE: &str = "scenedeck.ftl";

/// The variables each message's value reads, keyed by message id.
type Catalog = BTreeMap<String, BTreeSet<String>>;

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
    let messages: BTreeMap<&str, &ast::Message<&str>> = resource
        .body
        .iter()
        .filter_map(|entry| match entry {
            ast::Entry::Message(message) => Some((message.id.name, message)),
            _ => None,
        })
        .collect();
    Ok(messages
        .keys()
        .map(|id| (id.to_string(), message_variables(id, &messages)))
        .collect())
}

fn line_of(source: &str, byte_offset: usize) -> usize {
    source[..byte_offset].matches('\n').count() + 1
}

/// The variables a message's value reads, through selectors, function
/// arguments and the messages it references. A referenced message is
/// resolved with the caller's arguments, so its variables count too.
fn message_variables<'a>(
    id: &'a str,
    messages: &'a BTreeMap<&'a str, &'a ast::Message<&'a str>>,
) -> BTreeSet<String> {
    let mut variables = Variables {
        messages,
        entered: BTreeSet::new(),
        names: BTreeSet::new(),
    };
    variables.message(id, None);
    variables.names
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
    let Some(english) = catalogs.english.get(&call.id) else {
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
                .filter_map(|(locale, catalog)| Some((locale.as_str(), catalog.get(&call.id)?))),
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

fn rust_sources(directory: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(directory)
        .unwrap_or_else(|error| panic!("cannot list {}: {error}", directory.display()));
    let mut files = Vec::new();
    for entry in entries {
        let path = entry
            .unwrap_or_else(|error| panic!("cannot list {}: {error}", directory.display()))
            .path();
        if path.is_dir() {
            files.extend(rust_sources(&path));
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

/// `(locale, .ftl text)` for every catalog directory under `i18n/`.
fn shipped_catalog_sources() -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("i18n");
    let entries = std::fs::read_dir(&root)
        .unwrap_or_else(|error| panic!("cannot list {}: {error}", root.display()));
    let mut sources: Vec<_> = entries
        .map(|entry| {
            let directory = entry
                .unwrap_or_else(|error| panic!("cannot list {}: {error}", root.display()))
                .path();
            let locale = directory
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_else(|| panic!("locale directory {} is not utf-8", directory.display()))
                .to_string();
            let path = directory.join(CATALOG_FILE);
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
            (locale, text)
        })
        .collect();
    sources.sort();
    sources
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
    let sources = shipped_catalog_sources();
    let catalogs = Catalogs::parse(
        sources
            .iter()
            .map(|(locale, text)| (locale.as_str(), text.as_str())),
    )
    .unwrap_or_else(|errors| panic!("Fluent catalogs do not parse:\n{}", errors.join("\n")));

    let root = src_root();
    let mut call_count = 0;
    let mut offenders = Vec::new();
    for path in rust_sources(&root) {
        let source = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
        let label = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .display()
            .to_string();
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

mod self_tests {
    use super::*;

    fn offenders(source: &str, english: &str, translations: &[(&str, &str)]) -> Vec<String> {
        let catalogs = Catalogs::parse(
            std::iter::once((SOURCE_LOCALE, english)).chain(translations.iter().copied()),
        )
        .expect("fixture catalogs parse");
        file_offenders("fixture.rs", source, &catalogs).1
    }

    #[test]
    fn a_call_that_matches_every_locale_passes() {
        let source = r#"fn f() { fl!(LANGUAGE_LOADER, "greeting", user = name,); }"#;
        let problems = offenders(
            source,
            "greeting = Hello { $user }",
            &[("de", "greeting = Hallo { $user }")],
        );
        assert!(problems.is_empty(), "{problems:?}");
    }

    #[test]
    fn a_renamed_english_variable_is_reported() {
        let source = r#"fn f() { fl!(LANGUAGE_LOADER, "greeting", user = name); }"#;
        let problems = offenders(source, "greeting = Hello { $person }", &[]);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].contains("fixture.rs:1: en"), "{problems:?}");
    }

    #[test]
    fn a_call_without_arguments_to_a_message_with_variables_is_reported() {
        let source = r#"fn f() { fl!(LANGUAGE_LOADER, "greeting"); }"#;
        let problems = offenders(source, "greeting = Hello { $user }", &[]);
        assert_eq!(problems.len(), 1, "{problems:?}");
    }

    #[test]
    fn an_unknown_message_id_is_reported() {
        let source = r#"fn f() { fl!(LANGUAGE_LOADER, "farewell"); }"#;
        let problems = offenders(source, "greeting = Hello", &[]);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].contains("not in the en catalog"),
            "{problems:?}"
        );
    }

    #[test]
    fn a_translation_that_reads_other_variables_is_reported() {
        let source = r#"fn f() { fl!(LANGUAGE_LOADER, "greeting", user = name); }"#;
        let problems = offenders(
            source,
            "greeting = Hello { $user }",
            &[("de", "greeting = Hallo { $name }"), ("es", "other = Hola")],
        );
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].contains(": de message"), "{problems:?}");
    }

    #[test]
    fn calls_inside_other_macros_and_call_arguments_are_checked() {
        let source = r#"fn f() {
            assert_eq!(
                format!("{}", fl!(LANGUAGE_LOADER, "outer", inner = fl!(LANGUAGE_LOADER, "inner"))),
                "",
            );
        }"#;
        let catalogs = Catalogs::parse([(SOURCE_LOCALE, "outer = { $inner }\ninner = x")])
            .expect("fixture catalogs parse");
        let (calls, problems) = file_offenders("fixture.rs", source, &catalogs);
        assert_eq!((calls, problems.len()), (2, 0), "{problems:?}");
    }

    #[test]
    fn variables_are_read_through_selectors_functions_and_message_references() {
        let english = "\
base = { $name }
count = { $n ->
    [one] one { $item }
   *[other] { NUMBER($total) } { base } { base-titled.title }
}
base-titled = x
    .title = { $title }
";
        let catalogs = Catalogs::parse([(SOURCE_LOCALE, english)]).expect("fixture catalogs parse");
        let expected: BTreeSet<_> = ["item", "n", "name", "title", "total"]
            .into_iter()
            .map(String::from)
            .collect();
        assert_eq!(catalogs.english["count"], expected);
    }

    #[test]
    fn a_call_of_another_shape_is_reported_instead_of_skipped() {
        for source in [
            r#"fn f() { fl!(LANGUAGE_LOADER); }"#,
            r#"fn f() { fl!(LANGUAGE_LOADER, "greeting", user = a, user = b); }"#,
            r#"fn f() { fl!(LANGUAGE_LOADER, "greeting", "title"); }"#,
        ] {
            let problems = offenders(source, "greeting = Hello { $user }", &[]);
            assert_eq!(problems.len(), 1, "{source}: {problems:?}");
            assert!(problems[0].contains("fl! call is not"), "{problems:?}");
        }
    }

    #[test]
    fn a_catalog_syntax_error_is_reported_with_its_line() {
        let errors = Catalogs::parse([(SOURCE_LOCALE, "ok = fine\nbroken = { ! }\nnext = x\n")])
            .err()
            .expect("a broken catalog is refused");
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].starts_with("  en/scenedeck.ftl:2:"), "{errors:?}");
    }
}

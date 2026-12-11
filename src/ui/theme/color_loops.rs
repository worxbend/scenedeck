//! Find `@define-color` loops across the stylesheets the theme installs.
//!
//! GTK looks a named color up by name across every provider. A loop such as
//! `scenedeck_header -> headerbar_bg_color -> scenedeck_header` raises no
//! parse error; every color GTK resolves through it turns white or black.
//! The base stylesheet maps libadwaita's named colors onto the SceneDeck
//! palette, so a custom theme that defines a palette color from one of those
//! names closes exactly such a loop.

use std::collections::{HashMap, HashSet};

use cssparser::{ParseError, Parser, Token};

/// The first named-color loop across `sheets`, in installation order, as the
/// chain of names that closes it. A later sheet's definition of a name
/// replaces an earlier one, as GTK's lookup does.
pub(super) fn find_color_loop(sheets: &[&str]) -> Option<Vec<String>> {
    let mut references = HashMap::new();
    for sheet in sheets {
        references.extend(color_definitions(sheet));
    }
    let mut names: Vec<&str> = references.keys().map(String::as_str).collect();
    names.sort_unstable();
    let mut finished = HashSet::new();
    names
        .into_iter()
        .find_map(|name| loop_from(name, &references, &mut finished))
}

/// Depth-first walk from `start`, kept iterative because a custom stylesheet
/// can chain thousands of names.
fn loop_from<'a>(
    start: &'a str,
    references: &'a HashMap<String, Vec<String>>,
    finished: &mut HashSet<&'a str>,
) -> Option<Vec<String>> {
    if finished.contains(start) {
        return None;
    }
    // Each frame is a name on the current path and the next reference to try.
    let mut path: Vec<(&'a str, usize)> = vec![(start, 0)];
    while let Some((name, next)) = path.last_mut() {
        let Some(reference) = references.get(*name).and_then(|refs| refs.get(*next)) else {
            finished.insert(*name);
            path.pop();
            continue;
        };
        *next += 1;
        let reference = reference.as_str();
        if let Some(begin) = path.iter().position(|(seen, _)| *seen == reference) {
            let mut names: Vec<String> = path[begin..]
                .iter()
                .map(|(seen, _)| (*seen).to_owned())
                .collect();
            names.push(reference.to_owned());
            return Some(names);
        }
        if !finished.contains(reference) {
            path.push((reference, 0));
        }
    }
    None
}

/// Each top-level `@define-color name value;` as the name and the named
/// colors its value refers to.
fn color_definitions(css: &str) -> Vec<(String, Vec<String>)> {
    let mut parser = Parser::new(css);
    let mut definitions = Vec::new();
    while let Ok(token) = parser.next() {
        let Token::AtKeyword(keyword) = token else {
            continue;
        };
        if !keyword.eq_ignore_ascii_case("define-color") {
            continue;
        }
        let Ok(Token::Ident(name)) = parser.next() else {
            continue;
        };
        let name = name.to_string();
        let mut references = Vec::new();
        collect_references(&mut parser, &mut references);
        definitions.push((name, references));
    }
    definitions
}

/// Collect `@name` references up to the end of the declaration, including
/// those nested in functions such as `mix()` and `alpha()`.
fn collect_references(parser: &mut Parser<'_>, references: &mut Vec<String>) {
    while let Ok(token) = parser.next() {
        match token {
            Token::Semicolon => return,
            Token::AtKeyword(name) => references.push(name.to_string()),
            Token::Function(_) | Token::ParenthesisBlock => {
                let nested: Result<(), ParseError<()>> = parser.parse_nested_block(|nested| {
                    collect_references(nested, references);
                    Ok(())
                });
                // A malformed nested block only ends this declaration early.
                if nested.is_err() {
                    return;
                }
            }
            _ => {}
        }
    }
}

//! Self-tests for the function-size budget: what a function's length is,
//! and how a length is judged against the cap and an exact ceiling.

use super::scanner::{function_lines, judge_functions};

const CAP: usize = 80;

/// A function named `grown` that spans `lines` lines, behind a doc comment.
fn function_spanning(lines: usize) -> String {
    let body = "    step();\n".repeat(lines - 2);
    format!("/// Doc comments do not count.\n#[inline]\nfn grown() {{\n{body}}}")
}

/// Measure `source` as if it were the file `new.rs`, then judge it.
fn judge_source(source: &str, ceilings: &[(&str, usize)]) -> Vec<String> {
    let functions: Vec<(String, usize)> = function_lines(source)
        .into_iter()
        .map(|function| (format!("new.rs::{}", function.name), function.lines))
        .collect();
    judge_functions(&functions, ceilings, CAP)
}

#[test]
fn function_lines_names_and_measures_every_production_function() {
    let source = [
        "/// Documented.",
        "#[inline]",
        "pub fn free() {",
        "    fn nested() {}",
        "}",
        "struct Deck;",
        "impl Deck {",
        "    fn new() -> Self {",
        "        Deck",
        "    }",
        "    #[cfg(test)]",
        "    fn fixture() {}",
        "}",
        "impl std::fmt::Display for &Deck {",
        "    fn fmt(&self, _: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { Ok(()) }",
        "}",
        "trait Shape {",
        "    fn sides(&self) -> usize;",
        "    fn corners(&self) -> usize {",
        "        self.sides()",
        "    }",
        "}",
        "mod inner { fn deep() {} }",
        "#[cfg(test)]",
        "mod tests { fn helper() {} }",
    ]
    .join("\n");
    let measured: Vec<(String, usize)> = function_lines(&source)
        .into_iter()
        .map(|function| (function.name, function.lines))
        .collect();
    let expected = [
        ("free", 3),
        ("free::nested", 1),
        ("Deck::new", 3),
        ("<Deck as Display>::fmt", 1),
        ("Shape::corners", 3),
        ("inner::deep", 1),
    ]
    .map(|(name, lines)| (name.to_owned(), lines));
    assert_eq!(measured, expected);
}

#[test]
fn function_budget_rejects_a_new_function_over_the_cap() {
    assert!(judge_source(&function_spanning(CAP), &[]).is_empty());
    let grown = judge_source(&function_spanning(90), &[]);
    assert_eq!(grown, ["  new.rs::grown: 90 lines, ceiling 80"]);
}

#[test]
fn function_budget_holds_a_listed_function_to_its_exact_ceiling() {
    let judge = |lines| judge_functions(&[("a.rs::f".to_owned(), lines)], &[("a.rs::f", 120)], CAP);
    assert!(judge(120).is_empty());
    assert_eq!(judge(121), ["  a.rs::f: 121 lines, ceiling 120"]);
    assert_eq!(
        judge(119),
        ["  a.rs::f: 119 lines, ceiling 120: lower it to 119"]
    );
    assert_eq!(
        judge(CAP),
        ["  a.rs::f: 80 lines, ceiling 120 but within the cap of 80: remove it"]
    );
}

#[test]
fn function_budget_rejects_rows_that_name_no_function_one_twice_or_two() {
    let twins = [("a.rs::f".to_owned(), 10), ("a.rs::f".to_owned(), 90)];
    let ambiguous = judge_functions(&twins, &[("a.rs::f", 90)], CAP);
    assert!(
        ambiguous.iter().any(|hit| hit.contains("names 2 of them")),
        "{ambiguous:?}"
    );

    let single = [("a.rs::f".to_owned(), 90)];
    let gone = judge_functions(&single, &[("a.rs::f", 90), ("a.rs::gone", 90)], CAP);
    assert_eq!(
        gone,
        ["  a.rs::gone: names no function this check reads, remove its ceiling"]
    );
    let repeated = judge_functions(&single, &[("a.rs::f", 90), ("a.rs::f", 90)], CAP);
    assert_eq!(repeated, ["  a.rs::f: repeats an earlier row, remove it"]);
}

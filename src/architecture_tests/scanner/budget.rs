//! Ceilings on what a file may hold: text matches, forbidden lines,
//! production lines and lines of test code; and on the lines of each
//! production function.

use std::path::{Path, PathBuf};

use syn::spanned::Spanned;
use syn::visit::{self, Visit};

use super::cfg::test_only;
use super::files::{read_source, source_files};
use super::forbidden::Forbidden;
use super::functions::function_lines;
use super::visitor::source_violations_in;

/// Counts the lines that test-only items span, attributes and doc comments
/// included. It does not descend into a test-only item, so nothing is
/// counted twice.
#[derive(Default)]
struct TestOnlyLines {
    lines: usize,
}

macro_rules! count_test_only {
    ($($method:ident($node:ident)),* $(,)?) => {
        $(fn $method(&mut self, node: &'ast syn::$node) {
            if test_only(&node.attrs) {
                let span = node.span();
                self.lines += span.end().line + 1 - span.start().line;
            } else {
                visit::$method(self, node);
            }
        })*
    };
}

impl<'ast> Visit<'ast> for TestOnlyLines {
    count_test_only! {
        visit_file(File),
        visit_item_const(ItemConst), visit_item_enum(ItemEnum),
        visit_item_extern_crate(ItemExternCrate), visit_item_fn(ItemFn),
        visit_item_foreign_mod(ItemForeignMod), visit_item_impl(ItemImpl),
        visit_item_macro(ItemMacro), visit_item_mod(ItemMod),
        visit_item_static(ItemStatic), visit_item_struct(ItemStruct),
        visit_item_trait(ItemTrait), visit_item_trait_alias(ItemTraitAlias),
        visit_item_type(ItemType), visit_item_union(ItemUnion), visit_item_use(ItemUse),
        visit_impl_item_const(ImplItemConst), visit_impl_item_fn(ImplItemFn),
        visit_impl_item_macro(ImplItemMacro), visit_impl_item_type(ImplItemType),
        visit_trait_item_const(TraitItemConst), visit_trait_item_fn(TraitItemFn),
        visit_trait_item_macro(TraitItemMacro), visit_trait_item_type(TraitItemType),
        visit_foreign_item_fn(ForeignItemFn), visit_foreign_item_macro(ForeignItemMacro),
        visit_foreign_item_static(ForeignItemStatic), visit_foreign_item_type(ForeignItemType),
        visit_field(Field), visit_variant(Variant), visit_arm(Arm),
        visit_local(Local), visit_stmt_macro(StmtMacro), visit_field_value(FieldValue),
        visit_expr_array(ExprArray), visit_expr_assign(ExprAssign),
        visit_expr_async(ExprAsync), visit_expr_await(ExprAwait),
        visit_expr_binary(ExprBinary), visit_expr_block(ExprBlock),
        visit_expr_break(ExprBreak), visit_expr_call(ExprCall),
        visit_expr_cast(ExprCast), visit_expr_closure(ExprClosure),
        visit_expr_const(ExprConst), visit_expr_continue(ExprContinue),
        visit_expr_field(ExprField), visit_expr_for_loop(ExprForLoop),
        visit_expr_group(ExprGroup), visit_expr_if(ExprIf),
        visit_expr_index(ExprIndex), visit_expr_infer(ExprInfer),
        visit_expr_let(ExprLet), visit_expr_lit(ExprLit),
        visit_expr_loop(ExprLoop), visit_expr_macro(ExprMacro),
        visit_expr_match(ExprMatch), visit_expr_method_call(ExprMethodCall),
        visit_expr_paren(ExprParen),
        visit_expr_path(ExprPath), visit_expr_range(ExprRange),
        visit_expr_raw_addr(ExprRawAddr), visit_expr_reference(ExprReference),
        visit_expr_repeat(ExprRepeat), visit_expr_return(ExprReturn),
        visit_expr_struct(ExprStruct), visit_expr_try(ExprTry),
        visit_expr_try_block(ExprTryBlock), visit_expr_tuple(ExprTuple),
        visit_expr_unary(ExprUnary), visit_expr_unsafe(ExprUnsafe),
        visit_expr_while(ExprWhile), visit_expr_yield(ExprYield),
    }
}

/// Lines of `source` that ship.
///
/// Every line counts except those spanned by test-only items, wherever they
/// sit. A first-`#[cfg(test)]` cut-off would drop the production code that
/// follows an interleaved test helper.
pub(in crate::architecture_tests) fn production_line_count(source: &str) -> usize {
    let syntax = syn::parse_file(source).expect("architecture scanner requires valid Rust");
    let mut test_only_lines = TestOnlyLines::default();
    test_only_lines.visit_file(&syntax);
    source.lines().count() - test_only_lines.lines
}

/// Count literal `pattern` matches under `scope`.
///
/// Every ceiling is exact. A file over its ceiling fails, and so does a file
/// under it, until the ceiling is lowered to the count. A file with matches
/// and no ceiling fails: a new file joins the list on purpose. A ceiling of
/// zero, or one whose key names no production file, fails as stale. This
/// counts source text, not lines and not syntax, so tests and comments count,
/// and it ignores whitespace, so a match split over lines counts once.
pub(in crate::architecture_tests) fn ratchet(
    scope: &str,
    pattern: &str,
    ceilings: &[(&str, usize)],
) -> Vec<String> {
    assert!(
        pattern.chars().any(|c| !c.is_whitespace()),
        "ratchet pattern must not be blank"
    );
    let counted =
        format!("occurrences of {pattern:?} (whitespace ignored; tests and comments count)");
    exact_ratchet(scope, ceilings, &counted, |_, source| {
        text_match_count(source, pattern)
    })
}

/// Matches of `pattern` in `source` once whitespace is gone from both.
///
/// rustfmt puts each call of a long method chain on its own line, so a
/// literal match would miss `nav.state.borrow()` written over three lines
/// and a ratchet could be evaded by formatting alone.
pub(in crate::architecture_tests) fn text_match_count(source: &str, pattern: &str) -> usize {
    without_whitespace(source)
        .matches(&without_whitespace(pattern))
        .count()
}

fn without_whitespace(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

/// Count the production lines under `scope` that name a `forbidden` term.
///
/// The ceilings work as in [`ratchet`], but a line counts once however many
/// terms it names, and test-only items never count.
pub(in crate::architecture_tests) fn violation_ratchet(
    scope: &str,
    forbidden: &[Forbidden<'_>],
    ceilings: &[(&str, usize)],
) -> Vec<String> {
    exact_ratchet(scope, ceilings, "forbidden lines", |path, source| {
        source_violations_in(path, source, forbidden).len()
    })
}

/// Judge every production file under `scope` by `count` against its exact
/// ceiling.
fn exact_ratchet(
    scope: &str,
    ceilings: &[(&str, usize)],
    counted: &str,
    count: impl Fn(&Path, &str) -> usize,
) -> Vec<String> {
    judge_files(&source_files(), scope, ceilings, |path, source, ceiling| {
        ratchet_offence(source_key(path), count(path, source), counted, ceiling)
    })
}

/// Judge each of `files` by `count` against its exact ceiling, as
/// [`ratchet`] does, for checks that read test sources too. A row must name
/// one of `files`.
pub(in crate::architecture_tests) fn count_ratchet(
    files: &[PathBuf],
    ceilings: &[(&str, usize)],
    counted: &str,
    count: impl Fn(&Path, &str) -> usize,
) -> Vec<String> {
    judge_files(files, "", ceilings, |path, source, ceiling| {
        ratchet_offence(source_key(path), count(path, source), counted, ceiling)
    })
}

/// Judge every file of `files` under `scope` with `verdict`, given its
/// source and the ceiling its row in `ceilings` holds. Rows that name none
/// of `files`, or repeat a key, are reported first.
fn judge_files(
    files: &[PathBuf],
    scope: &str,
    ceilings: &[(&str, usize)],
    verdict: impl Fn(&Path, &str, Option<usize>) -> Option<String>,
) -> Vec<String> {
    let mut offences = stale_rows(ceilings, "file", |key| {
        files.iter().filter(|path| *path == Path::new(key)).count()
    });
    offences.extend(
        files
            .iter()
            .filter(|path| path.starts_with(scope))
            .filter_map(|path| {
                verdict(
                    path,
                    &read_source(path),
                    ceiling_of(source_key(path), ceilings),
                )
            }),
    );
    offences
}

/// Judge one file's `count` of `counted` things against its ceiling.
fn ratchet_offence(
    key: &str,
    count: usize,
    counted: &str,
    ceiling: Option<usize>,
) -> Option<String> {
    let verdict = match ceiling {
        None if count == 0 => return None,
        None => "no ceiling".to_owned(),
        Some(ceiling) if count > ceiling => format!("ceiling {ceiling}"),
        Some(ceiling) if count == 0 => format!("ceiling {ceiling}: remove it"),
        Some(ceiling) if count < ceiling => format!("ceiling {ceiling}: lower it to {count}"),
        Some(_) => return None,
    };
    Some(format!("  {key}: {count} {counted}, {verdict}"))
}

/// A size limit: what a file is measured by, and the most an unlisted file
/// may hold.
pub(in crate::architecture_tests) struct Budget {
    /// The most an unlisted file may measure.
    pub(in crate::architecture_tests) cap: usize,
    /// What `measure` counts, as the report names it.
    pub(in crate::architecture_tests) unit: &'static str,
    pub(in crate::architecture_tests) measure: fn(&str) -> usize,
}

/// Check the production line count of every file under `scope`.
///
/// A listed file fails above its own ceiling and below it, until the ceiling
/// is lowered to the count; once the count is within `default_ceiling` the
/// row goes. Any other file fails above `default_ceiling`, so a file cannot
/// grow past the cap unnoticed. A key that names no production file fails.
pub(in crate::architecture_tests) fn line_budget(
    scope: &str,
    ceilings: &[(&str, usize)],
    default_ceiling: usize,
) -> Vec<String> {
    let budget = Budget {
        cap: default_ceiling,
        unit: "production lines",
        measure: production_line_count,
    };
    judge_files(&source_files(), scope, ceilings, |path, source, ceiling| {
        budget_offence(source_key(path), (budget.measure)(source), ceiling, &budget)
    })
}

/// Check each of `files` against `budget`, as [`line_budget`] does: a
/// listed file against its exact ceiling until it fits the cap, any other
/// file against the cap. A row must name one of `files`.
pub(in crate::architecture_tests) fn size_budget(
    files: &[PathBuf],
    ceilings: &[(&str, usize)],
    budget: &Budget,
) -> Vec<String> {
    judge_files(files, "", ceilings, |path, source, ceiling| {
        budget_offence(source_key(path), (budget.measure)(source), ceiling, budget)
    })
}

/// Judge one file's `count` against its own ceiling, or against the cap of
/// `budget` when it has none.
fn budget_offence(
    key: &str,
    count: usize,
    ceiling: Option<usize>,
    budget: &Budget,
) -> Option<String> {
    capped_verdict(count, ceiling, budget.cap)
        .map(|verdict| format!("  {key}: {count} {}, {verdict}", budget.unit))
}

/// What is wrong with `count` against its own exact ceiling, or against
/// `cap` when it has none. A listed count within the cap no longer needs
/// its row.
fn capped_verdict(count: usize, ceiling: Option<usize>, cap: usize) -> Option<String> {
    match ceiling {
        None if count > cap => Some(format!("ceiling {cap}")),
        None => None,
        Some(ceiling) if count > ceiling => Some(format!("ceiling {ceiling}")),
        Some(ceiling) if count <= cap => Some(format!(
            "ceiling {ceiling} but within the cap of {cap}: remove it"
        )),
        Some(ceiling) if count < ceiling => Some(format!("ceiling {ceiling}: lower it to {count}")),
        Some(_) => None,
    }
}

/// Check every production function against `cap` lines, as
/// [`line_budget`] checks files: a function with a row in `ceilings`, keyed
/// `file::name`, against its exact ceiling until it fits the cap, any other
/// function against the cap.
pub(in crate::architecture_tests) fn function_budget(
    ceilings: &[(&str, usize)],
    cap: usize,
) -> Vec<String> {
    let functions: Vec<(String, usize)> = source_files()
        .iter()
        .flat_map(|path| {
            function_lines(&read_source(path))
                .into_iter()
                .map(move |function| {
                    (
                        format!("{}::{}", source_key(path), function.name),
                        function.lines,
                    )
                })
        })
        .collect();
    judge_functions(&functions, ceilings, cap)
}

/// Judge each of `functions`, given as `(key, lines)`, as
/// [`function_budget`] does. A row must name exactly one of them: two
/// functions behind one key could not share an exact ceiling.
pub(in crate::architecture_tests) fn judge_functions(
    functions: &[(String, usize)],
    ceilings: &[(&str, usize)],
    cap: usize,
) -> Vec<String> {
    let mut offences = stale_rows(ceilings, "function", |key| {
        functions.iter().filter(|(name, _)| name == key).count()
    });
    offences.extend(functions.iter().filter_map(|(key, lines)| {
        capped_verdict(*lines, ceiling_of(key, ceilings), cap)
            .map(|verdict| format!("  {key}: {lines} lines, {verdict}"))
    }));
    offences
}

/// Every line of `source`.
pub(in crate::architecture_tests) fn line_count(source: &str) -> usize {
    source.lines().count()
}

/// Lines of `source` inside inline test-only modules, `#[cfg(test)] mod
/// tests { .. }` and the like, attributes included. An out-of-line test
/// module is a file of its own and does not count here.
pub(in crate::architecture_tests) fn inline_test_module_lines(source: &str) -> usize {
    let syntax = syn::parse_file(source).expect("architecture scanner requires valid Rust");
    let mut lines = InlineTestModuleLines::default();
    lines.visit_file(&syntax);
    lines.lines
}

#[derive(Default)]
struct InlineTestModuleLines {
    lines: usize,
}

impl<'ast> Visit<'ast> for InlineTestModuleLines {
    fn visit_item_mod(&mut self, node: &'ast syn::ItemMod) {
        if node.content.is_some() && test_only(&node.attrs) {
            let span = node.span();
            self.lines += span.end().line + 1 - span.start().line;
        } else {
            visit::visit_item_mod(self, node);
        }
    }
}

/// The ceiling row for `key`, if the table has one.
fn ceiling_of(key: &str, ceilings: &[(&str, usize)]) -> Option<usize> {
    ceilings
        .iter()
        .find(|(name, _)| *name == key)
        .map(|(_, ceiling)| *ceiling)
}

/// Ceiling rows that can never be judged: a key that names none of the
/// checked things, such as a file or function that was renamed, moved or
/// deleted, a key that names more than one, and a key that an earlier row
/// already holds. `named` counts the checked things a key names, and
/// `thing` is what they are, as the report calls them.
fn stale_rows(
    ceilings: &[(&str, usize)],
    thing: &str,
    named: impl Fn(&str) -> usize,
) -> Vec<String> {
    ceilings
        .iter()
        .enumerate()
        .filter_map(|(row, (key, _))| {
            if ceilings[..row].iter().any(|(earlier, _)| earlier == key) {
                return Some(format!("  {key}: repeats an earlier row, remove it"));
            }
            match named(key) {
                0 => Some(format!(
                    "  {key}: names no {thing} this check reads, remove its ceiling"
                )),
                1 => None,
                many => Some(format!(
                    "  {key}: names {many} of them, rename one so the row names one {thing}"
                )),
            }
        })
        .collect()
}

/// The table key for a source path: its path under `src/`.
fn source_key(path: &Path) -> &str {
    path.to_str().expect("source path is utf-8")
}

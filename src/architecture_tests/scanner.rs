//! A `syn`-based scanner over the crate sources. Outside the test-layout
//! checks, test-only items never count.

mod budget;
mod cfg;
mod files;
mod forbidden;
mod functions;
mod test_layout;
mod visitor;

pub(super) use budget::{
    count_ratchet, function_budget, inline_test_module_lines, judge_functions, line_budget,
    line_count, production_line_count, ratchet, size_budget, text_match_count, violation_ratchet,
    Budget,
};
pub(super) use cfg::test_only;
pub(super) use files::{
    file_module, module_files, read_regular_utf8, read_source, rust_files_under, source_files,
    src_root, test_source_files, SOURCE_TEXT_LIMIT,
};
pub(super) use forbidden::Forbidden;
pub(super) use functions::function_lines;
pub(super) use test_layout::{test_layout, TestLayout};
pub(super) use visitor::{source_violations, source_violations_in, violations};

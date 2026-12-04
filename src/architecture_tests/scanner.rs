//! A `syn`-based scanner over the crate sources. Outside the test-layout
//! checks, test-only items never count.

mod budget;
mod cfg;
mod files;
mod forbidden;
mod test_layout;
mod visitor;

pub(super) use budget::{
    count_ratchet, inline_test_module_lines, line_budget, line_count, production_line_count,
    ratchet, size_budget, text_match_count, violation_ratchet, Budget,
};
pub(super) use files::{module_files, source_files, src_root, test_source_files};
pub(super) use forbidden::Forbidden;
pub(super) use test_layout::{test_layout, TestLayout};
pub(super) use visitor::{source_violations, source_violations_in, violations};

//! A `syn`-based scanner over production sources. Test-only items never count.

mod budget;
mod cfg;
mod files;
mod forbidden;
mod visitor;

pub(super) use budget::{
    line_budget, production_line_count, ratchet, text_match_count, violation_ratchet,
};
pub(super) use files::{module_files, source_files, src_root};
pub(super) use forbidden::Forbidden;
pub(super) use visitor::{source_violations, source_violations_in, violations};

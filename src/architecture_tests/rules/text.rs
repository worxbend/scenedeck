//! Storage and infrastructure return values. Sentences live in presentation.

use std::path::Path;

use crate::architecture_tests::scanner::{
    source_files, src_root, test_source_files, text_match_count,
};

/// Tokens that render a catalog sentence. The loader module owns both.
const TEXT_TOKENS: &[&str] = &["fl!(", "LANGUAGE_LOADER"];

/// The Fluent loader, the file and the directory beside it.
fn is_loader(path: &Path) -> bool {
    path == Path::new("infra/i18n.rs") || path.starts_with("infra/i18n")
}

/// Storage and infra name no catalog. `infra::i18n` is the loader, so it
/// is the exception. The match is on source text, tests and comments
/// included, so neither token may appear at all.
#[test]
fn storage_and_infra_return_values_not_text() {
    let mut offenders = Vec::new();
    for path in source_files().into_iter().chain(test_source_files()) {
        let in_scope = path.starts_with("storage") || path.starts_with("infra");
        if !in_scope || is_loader(&path) {
            continue;
        }
        let source = std::fs::read_to_string(src_root().join(&path))
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
        for token in TEXT_TOKENS {
            if text_match_count(&source, token) > 0 {
                offenders.push(format!("  {}: {token}", path.display()));
            }
        }
    }

    assert!(
        offenders.is_empty(),
        "storage and infra return values; word them in src/presentation/. \
         src/infra/i18n is the loader:\n{}",
        offenders.join("\n")
    );
}

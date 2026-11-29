//! Labels for the Diagnostics context: Doctor severities.

use i18n_embed_fl::fl;

use super::LocalizedLabel;
use crate::domain::diagnostics::diagnostic::DiagnosticSeverity;
use crate::infra::i18n::LANGUAGE_LOADER;

impl LocalizedLabel for DiagnosticSeverity {
    fn label(&self) -> String {
        match self {
            Self::Info => fl!(LANGUAGE_LOADER, "diag-label-info"),
            Self::Warning => fl!(LANGUAGE_LOADER, "diag-label-warning"),
            Self::Error => fl!(LANGUAGE_LOADER, "diag-label-error"),
        }
    }
}

/// How many diagnostics carry a severity, with correct plural wording for the
/// active locale (Fluent selects the plural category, not just
/// singular/other).
pub(crate) fn diagnostic_count_label(severity: DiagnosticSeverity, count: usize) -> String {
    let count = count as i64;
    match severity {
        DiagnosticSeverity::Info => fl!(LANGUAGE_LOADER, "diag-count-info", count = count),
        DiagnosticSeverity::Warning => fl!(LANGUAGE_LOADER, "diag-count-warning", count = count),
        DiagnosticSeverity::Error => fl!(LANGUAGE_LOADER, "diag-count-error", count = count),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn count_labels_use_singular_and_plural_wording() {
        assert_eq!(
            diagnostic_count_label(DiagnosticSeverity::Error, 1),
            "1 error"
        );
        assert_eq!(
            diagnostic_count_label(DiagnosticSeverity::Error, 2),
            "2 errors"
        );
        assert_eq!(
            diagnostic_count_label(DiagnosticSeverity::Warning, 1),
            "1 warning"
        );
        assert_eq!(
            diagnostic_count_label(DiagnosticSeverity::Warning, 3),
            "3 warnings"
        );
        assert_eq!(
            diagnostic_count_label(DiagnosticSeverity::Info, 1),
            "1 info item"
        );
        assert_eq!(
            diagnostic_count_label(DiagnosticSeverity::Info, 0),
            "0 info items"
        );
    }
}

//! Doctor rows and severity labels for the Diagnostics context.

use crate::fl;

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

/// A single architecture or configuration finding shown in the Doctor page.
#[derive(Debug, Clone)]
pub(crate) struct Diagnostic {
    /// Importance and grouping for the finding.
    pub(crate) severity: DiagnosticSeverity,
    /// Scene name this diagnostic refers to, if any.
    pub(crate) scene: Option<String>,
    /// Short user-facing description of the problem.
    pub(crate) message: String,
    /// Short human-readable fix suggestion.
    pub(crate) suggestion: Option<String>,
}

impl Diagnostic {
    /// User-facing row title combining scene context and message.
    pub(crate) fn title(&self) -> String {
        self.scene
            .as_deref()
            .map(|scene| format!("{scene}: {}", self.message))
            .unwrap_or_else(|| self.message.clone())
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

    #[test]
    fn diagnostic_title_includes_scene_context_when_present() {
        let diagnostic = Diagnostic {
            severity: DiagnosticSeverity::Warning,
            scene: Some("Main".to_string()),
            message: "depends on Raw".to_string(),
            suggestion: None,
        };

        assert_eq!(diagnostic.title(), "Main: depends on Raw");
    }

    #[test]
    fn diagnostic_title_uses_message_for_global_findings() {
        let diagnostic = Diagnostic {
            severity: DiagnosticSeverity::Info,
            scene: None,
            message: "No scene role assigned".to_string(),
            suggestion: None,
        };

        assert_eq!(diagnostic.title(), "No scene role assigned");
    }
}

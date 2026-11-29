//! Doctor severity icons and classes.

use crate::domain::diagnostics::diagnostic::DiagnosticSeverity;

/// Symbolic icon name for rows carrying `severity`.
pub(crate) const fn severity_icon_name(severity: DiagnosticSeverity) -> &'static str {
    match severity {
        DiagnosticSeverity::Info => "dialog-information-symbolic",
        DiagnosticSeverity::Warning => "dialog-warning-symbolic",
        DiagnosticSeverity::Error => "dialog-error-symbolic",
    }
}

/// CSS class applied to the severity icon.
pub(crate) const fn severity_css_class(severity: DiagnosticSeverity) -> &'static str {
    match severity {
        DiagnosticSeverity::Info => "diag-info",
        DiagnosticSeverity::Warning => "diag-warning",
        DiagnosticSeverity::Error => "diag-error",
    }
}

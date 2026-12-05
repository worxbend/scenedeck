//! Doctor findings in words, and severity icons and classes.

use crate::fl;

use crate::domain::diagnostics::diagnostic::{
    DiagnosticSeverity, DoctorFinding, DoctorFindingKind, EdgeRule,
};
use crate::infra::i18n::LANGUAGE_LOADER;
use crate::presentation::diagnostics::Diagnostic;
use crate::presentation::LocalizedLabel;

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

/// Localize one finding without reclassifying or reordering it.
pub(crate) fn format_finding(finding: DoctorFinding) -> Diagnostic {
    let scene = finding.scene.name;
    let (message, suggestion) = match finding.kind {
        DoctorFindingKind::NoRole => (
            fl!(LANGUAGE_LOADER, "doctor-no-role"),
            fl!(LANGUAGE_LOADER, "doctor-no-role-suggestion"),
        ),
        DoctorFindingKind::StaleEntry => (
            fl!(LANGUAGE_LOADER, "doctor-stale-entry"),
            fl!(LANGUAGE_LOADER, "doctor-stale-entry-suggestion"),
        ),
        DoctorFindingKind::ProtectedSwitchable { role } => (
            fl!(
                LANGUAGE_LOADER,
                "doctor-protected-switchable",
                role = role.label()
            ),
            fl!(LANGUAGE_LOADER, "doctor-protected-switchable-suggestion"),
        ),
        DoctorFindingKind::Edge { nested, rule } => edge_copy(rule, &nested.child.name),
        DoctorFindingKind::Cycle { nested } => (
            fl!(
                LANGUAGE_LOADER,
                "doctor-cycle",
                parent = scene.as_str(),
                child = nested.child.name.as_str()
            ),
            fl!(LANGUAGE_LOADER, "doctor-cycle-suggestion"),
        ),
    };
    Diagnostic {
        severity: finding.severity,
        scene: Some(scene),
        message,
        suggestion: Some(suggestion),
    }
}

fn edge_copy(rule: EdgeRule, child: &str) -> (String, String) {
    match rule {
        EdgeRule::PrimaryDebug => (
            fl!(LANGUAGE_LOADER, "doctor-edge-primary-debug", child = child),
            fl!(LANGUAGE_LOADER, "doctor-edge-primary-debug-suggestion"),
        ),
        EdgeRule::PrimaryRaw => (
            fl!(LANGUAGE_LOADER, "doctor-edge-primary-raw", child = child),
            fl!(LANGUAGE_LOADER, "doctor-edge-primary-raw-suggestion"),
        ),
        EdgeRule::ModulePrimary => (
            fl!(LANGUAGE_LOADER, "doctor-edge-module-primary", child = child),
            fl!(LANGUAGE_LOADER, "doctor-edge-module-primary-suggestion"),
        ),
        EdgeRule::RawNests => (
            fl!(LANGUAGE_LOADER, "doctor-edge-raw-nests", child = child),
            fl!(LANGUAGE_LOADER, "doctor-edge-raw-nests-suggestion"),
        ),
        EdgeRule::Forbidden => (
            fl!(LANGUAGE_LOADER, "doctor-edge-forbidden", child = child),
            fl!(LANGUAGE_LOADER, "doctor-edge-adjust-suggestion"),
        ),
        EdgeRule::OutsidePolicy => (
            fl!(LANGUAGE_LOADER, "doctor-edge-outside-policy", child = child),
            fl!(LANGUAGE_LOADER, "doctor-edge-adjust-suggestion"),
        ),
    }
}

#[cfg(test)]
mod tests;

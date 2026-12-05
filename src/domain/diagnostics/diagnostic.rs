//! Domain diagnostics produced by hardening checks.

use crate::domain::kernel::identity::SceneRef;
use crate::domain::program::role::SceneRole;

/// Severity used to sort and group diagnostics in the Doctor page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum DiagnosticSeverity {
    /// Informational issue that does not block normal workflows.
    Info,
    /// Suspicious setup that is allowed but likely worth correcting.
    Warning,
    /// Structural issue that can break or confuse scene operation.
    Error,
}

impl DiagnosticSeverity {
    /// Display order for summaries and grouped diagnostic rows.
    pub(crate) const DISPLAY_ORDER: [Self; 3] = [Self::Error, Self::Warning, Self::Info];

    /// Count diagnostics with this severity.
    pub(crate) fn count_in(self, diagnostics: &[Diagnostic]) -> usize {
        diagnostics.iter().filter(|d| d.severity == self).count()
    }
}

/// Unlocalized result of one Doctor rule, including its presentation arguments.
///
/// Rule evaluation only constructs these values; localized labels and Fluent
/// lookups belong to `ui::presenters::diagnostics::format_finding`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DoctorFinding {
    /// Importance used for the stable, most-severe-first ordering.
    pub(crate) severity: DiagnosticSeverity,
    /// Scene reported by the rule (also the parent argument for a cycle).
    pub(crate) scene: SceneRef,
    /// Rule identity and typed arguments, independent of the active locale.
    pub(crate) kind: DoctorFindingKind,
}

/// The nested scene an edge or cycle finding names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NestedScene {
    pub(crate) child: SceneRef,
}

/// Which architecture rule an edge finding reports.
///
/// Severity follows the rule: a primary scene wrapping Raw, and any edge
/// merely outside an allow-list, are warnings. Every other rule is an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EdgeRule {
    PrimaryDebug,
    PrimaryRaw,
    ModulePrimary,
    RawNests,
    Forbidden,
    OutsidePolicy,
}

impl EdgeRule {
    /// Importance of this rule on the Doctor page.
    pub(crate) const fn severity(self) -> DiagnosticSeverity {
        match self {
            Self::PrimaryRaw | Self::OutsidePolicy => DiagnosticSeverity::Warning,
            Self::PrimaryDebug | Self::ModulePrimary | Self::RawNests | Self::Forbidden => {
                DiagnosticSeverity::Error
            }
        }
    }
}

/// Doctor rule identities. Names stay [`SceneRef`]s until presentation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DoctorFindingKind {
    NoRole,
    StaleEntry,
    ProtectedSwitchable { role: SceneRole },
    Edge { nested: NestedScene, rule: EdgeRule },
    Cycle { nested: NestedScene },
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_order_prioritizes_actionable_findings() {
        assert_eq!(
            DiagnosticSeverity::DISPLAY_ORDER,
            [
                DiagnosticSeverity::Error,
                DiagnosticSeverity::Warning,
                DiagnosticSeverity::Info,
            ]
        );
    }

    #[test]
    fn count_in_filters_by_severity() {
        let diagnostics = vec![
            diagnostic(DiagnosticSeverity::Error),
            diagnostic(DiagnosticSeverity::Warning),
            diagnostic(DiagnosticSeverity::Warning),
        ];

        assert_eq!(DiagnosticSeverity::Error.count_in(&diagnostics), 1);
        assert_eq!(DiagnosticSeverity::Warning.count_in(&diagnostics), 2);
        assert_eq!(DiagnosticSeverity::Info.count_in(&diagnostics), 0);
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

    fn diagnostic(severity: DiagnosticSeverity) -> Diagnostic {
        Diagnostic {
            severity,
            scene: None,
            message: String::new(),
            suggestion: None,
        }
    }
}

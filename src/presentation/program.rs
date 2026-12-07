//! Labels for the Program context: scene roles and graph edge statuses.

use crate::fl;

use super::LocalizedLabel;
use crate::domain::program::graph::EdgeStatus;
use crate::domain::program::role::SceneRole;
use crate::infra::i18n::LANGUAGE_LOADER;

impl LocalizedLabel for SceneRole {
    fn label(&self) -> String {
        match self {
            Self::Primary => fl!(LANGUAGE_LOADER, "role-primary"),
            Self::Secondary => fl!(LANGUAGE_LOADER, "role-secondary"),
            Self::Module => fl!(LANGUAGE_LOADER, "role-module"),
            Self::Raw => fl!(LANGUAGE_LOADER, "role-raw"),
            Self::Debug => fl!(LANGUAGE_LOADER, "role-debug"),
            Self::Archive => fl!(LANGUAGE_LOADER, "role-archive"),
        }
    }
}

/// Label for a scene with no assigned role.
pub(crate) fn unassigned_role_label() -> String {
    fl!(LANGUAGE_LOADER, "role-unassigned")
}

/// The role's label, or the unassigned label when the scene has none.
pub(crate) fn role_label_or_unassigned(role: Option<SceneRole>) -> String {
    role.map_or_else(unassigned_role_label, |role| role.label())
}

/// The seven role subtitles, formatted once for a graph paint.
pub(crate) struct RoleSubtitles {
    primary: String,
    secondary: String,
    module: String,
    raw: String,
    debug: String,
    archive: String,
    unassigned: String,
}

impl RoleSubtitles {
    pub(crate) fn load() -> Self {
        Self {
            primary: SceneRole::Primary.label(),
            secondary: SceneRole::Secondary.label(),
            module: SceneRole::Module.label(),
            raw: SceneRole::Raw.label(),
            debug: SceneRole::Debug.label(),
            archive: SceneRole::Archive.label(),
            unassigned: unassigned_role_label(),
        }
    }

    pub(crate) fn for_role(&self, role: Option<SceneRole>) -> &str {
        match role {
            Some(SceneRole::Primary) => &self.primary,
            Some(SceneRole::Secondary) => &self.secondary,
            Some(SceneRole::Module) => &self.module,
            Some(SceneRole::Raw) => &self.raw,
            Some(SceneRole::Debug) => &self.debug,
            Some(SceneRole::Archive) => &self.archive,
            None => &self.unassigned,
        }
    }
}

/// Short explanation of a role for the Inventory role selectors.
pub(crate) fn role_description(role: SceneRole) -> String {
    match role {
        SceneRole::Primary => fl!(LANGUAGE_LOADER, "role-primary-desc"),
        SceneRole::Secondary => fl!(LANGUAGE_LOADER, "role-secondary-desc"),
        SceneRole::Module => fl!(LANGUAGE_LOADER, "role-module-desc"),
        SceneRole::Raw => fl!(LANGUAGE_LOADER, "role-raw-desc"),
        SceneRole::Debug => fl!(LANGUAGE_LOADER, "role-debug-desc"),
        SceneRole::Archive => fl!(LANGUAGE_LOADER, "role-archive-desc"),
    }
}

impl LocalizedLabel for EdgeStatus {
    fn label(&self) -> String {
        match self {
            Self::Ok => fl!(LANGUAGE_LOADER, "edge-status-ok-label"),
            Self::Warning => fl!(LANGUAGE_LOADER, "edge-status-warning-label"),
            Self::Forbidden => fl!(LANGUAGE_LOADER, "edge-status-forbidden-label"),
        }
    }
}

/// Tooltip used to explain this edge status in the graph summary.
pub(crate) fn edge_status_tooltip(status: EdgeStatus) -> String {
    match status {
        EdgeStatus::Ok => fl!(LANGUAGE_LOADER, "edge-status-ok-tooltip"),
        EdgeStatus::Warning => fl!(LANGUAGE_LOADER, "edge-status-warning-tooltip"),
        EdgeStatus::Forbidden => fl!(LANGUAGE_LOADER, "edge-status-forbidden-tooltip"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optional_role_label_uses_unassigned_fallback() {
        assert_eq!(role_label_or_unassigned(None), "Unassigned");
        assert_eq!(
            role_label_or_unassigned(Some(SceneRole::Primary)),
            "Primary"
        );
        let subtitles = RoleSubtitles::load();
        assert_eq!(subtitles.for_role(None), "Unassigned");
        assert_eq!(subtitles.for_role(Some(SceneRole::Primary)), "Primary");
    }

    #[test]
    fn edge_status_summary_text_explains_policy_result() {
        assert_eq!(EdgeStatus::Ok.label(), "OK");
        assert_eq!(
            edge_status_tooltip(EdgeStatus::Ok),
            "Edges that match the graph policy"
        );
        assert_eq!(EdgeStatus::Warning.label(), "Warning");
        assert_eq!(
            edge_status_tooltip(EdgeStatus::Warning),
            "Edges outside an allow-list"
        );
        assert_eq!(EdgeStatus::Forbidden.label(), "Forbidden");
        assert_eq!(
            edge_status_tooltip(EdgeStatus::Forbidden),
            "Edges forbidden by graph policy"
        );
    }
}

//! Labels for the Program context: scene roles.

use i18n_embed_fl::fl;

use super::LocalizedLabel;
use crate::domain::role::SceneRole;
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
    }
}

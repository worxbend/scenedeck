//! Scene role classification used by Live, Inventory, Graph, and Doctor.

use crate::domain::kernel::string_enum::string_enum;

string_enum! {
    /// Local classification assigned to an OBS scene. Declared in the order
    /// role selectors and summaries list the roles.
    ///
    /// No role is a default: an unassigned scene holds `Option::None`, and
    /// an unknown word in a hand-edited file is rejected, never guessed at.
    #[derive(Hash)]
    pub(crate) enum SceneRole {
        /// Live-switchable program scene.
        Primary => "primary",
        /// Valid scene hidden from Live by default.
        Secondary => "secondary",
        /// Reusable nested scene intended as a building block.
        Module => "module",
        /// Source-wrapper scene that should remain a leaf in the graph.
        Raw => "raw",
        /// Temporary test scene that should not be on a live path.
        Debug => "debug",
        /// Preserved scene excluded from active workflows.
        Archive => "archive",
    }
}

impl SceneRole {
    /// Whether this role is directly switchable from the Live page.
    pub(crate) const fn is_live_switchable(self) -> bool {
        matches!(self, Self::Primary)
    }

    /// Whether this role must stay a leaf in the scene graph.
    ///
    /// Raw wraps sources. An edge out of a leaf is forbidden for every
    /// target role, including a role added later, so the rule is not a list
    /// of pairs that a new role would miss.
    pub(crate) const fn stays_leaf(self) -> bool {
        matches!(self, Self::Raw)
    }
}

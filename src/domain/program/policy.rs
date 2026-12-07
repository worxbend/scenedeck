//! Which scene roles may nest which: the scene graph dependency policy.

use crate::domain::program::graph::EdgeStatus;
use crate::domain::program::role::SceneRole;

/// Typed role dependency rule.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub(crate) struct RoleDependency {
    /// Parent scene role.
    pub(crate) from: SceneRole,
    /// Nested child scene role.
    pub(crate) to: SceneRole,
}

impl RoleDependency {
    /// Build a typed role dependency rule.
    pub(crate) const fn new(from: SceneRole, to: SceneRole) -> Self {
        Self { from, to }
    }
}

/// Graph validation policy used by Doctor and the Graph page.
///
/// Fields stay private so a forbidden pair can enter only through [`Self::new`]
/// or [`Self::forbid`], which keep each pair once.
#[derive(Debug, Clone, Eq, PartialEq)]
pub(crate) struct GraphDependencyPolicy {
    primary_can_depend_on: Vec<SceneRole>,
    module_can_depend_on: Vec<SceneRole>,
    forbidden_edges: Vec<RoleDependency>,
}

impl Default for GraphDependencyPolicy {
    fn default() -> Self {
        Self::scene_architecture_defaults()
    }
}

impl GraphDependencyPolicy {
    /// Built-in SceneDeck architecture rules.
    ///
    /// These mirror the Doctor findings users already expect: Primary scenes
    /// should not depend on Debug or Raw scenes, Modules should not depend on
    /// Primary scenes, and Raw scenes should stay leaf nodes.
    fn scene_architecture_defaults() -> Self {
        Self::new(
            [
                SceneRole::Primary,
                SceneRole::Secondary,
                SceneRole::Module,
                SceneRole::Archive,
            ],
            [
                SceneRole::Secondary,
                SceneRole::Module,
                SceneRole::Raw,
                SceneRole::Debug,
                SceneRole::Archive,
            ],
            [
                RoleDependency::new(SceneRole::Primary, SceneRole::Debug),
                RoleDependency::new(SceneRole::Module, SceneRole::Primary),
            ],
        )
    }

    /// Allow-lists plus forbidden pairs. A repeated forbidden pair is stored once.
    ///
    /// An empty allow-list means that role has no allow-list constraint. This
    /// does not apply the built-in architecture defaults; [`Self::default`] does.
    pub(crate) fn new(
        primary_can_depend_on: impl IntoIterator<Item = SceneRole>,
        module_can_depend_on: impl IntoIterator<Item = SceneRole>,
        forbidden_edges: impl IntoIterator<Item = RoleDependency>,
    ) -> Self {
        let mut policy = Self {
            primary_can_depend_on: primary_can_depend_on.into_iter().collect(),
            module_can_depend_on: module_can_depend_on.into_iter().collect(),
            forbidden_edges: Vec::new(),
        };
        for edge in forbidden_edges {
            policy.push_forbidden(edge);
        }
        policy
    }

    /// Roles that Primary scenes may depend on without warning.
    pub(crate) fn primary_can_depend_on(&self) -> &[SceneRole] {
        &self.primary_can_depend_on
    }

    /// Roles that Module scenes may depend on without warning.
    pub(crate) fn module_can_depend_on(&self) -> &[SceneRole] {
        &self.module_can_depend_on
    }

    /// Role pairs that are always invalid. Each pair appears once.
    pub(crate) fn forbidden_edges(&self) -> &[RoleDependency] {
        &self.forbidden_edges
    }

    /// Replace the Primary-scene allow-list.
    pub(crate) fn with_primary_can_depend_on(
        mut self,
        roles: impl IntoIterator<Item = SceneRole>,
    ) -> Self {
        self.primary_can_depend_on = roles.into_iter().collect();
        self
    }

    /// Replace the Module-scene allow-list.
    pub(crate) fn with_module_can_depend_on(
        mut self,
        roles: impl IntoIterator<Item = SceneRole>,
    ) -> Self {
        self.module_can_depend_on = roles.into_iter().collect();
        self
    }

    /// Add one forbidden role pair. A pair already present is left as it is.
    pub(crate) fn forbid(mut self, from: SceneRole, to: SceneRole) -> Self {
        self.push_forbidden(RoleDependency::new(from, to));
        self
    }

    fn push_forbidden(&mut self, edge: RoleDependency) {
        if !self.forbidden_edges.contains(&edge) {
            self.forbidden_edges.push(edge);
        }
    }

    /// Classify the dependency edge `from → to`.
    ///
    /// Resolution order:
    /// 1. An unassigned endpoint can't be checked → `Ok`.
    /// 2. A leaf role nesting anything → `Forbidden`.
    /// 3. An explicit forbidden pair → `Forbidden`.
    /// 4. A non-empty allow-list for the source role that doesn't list the
    ///    target role → `Warning`. An empty list means no constraint.
    /// 5. Otherwise → `Ok`.
    pub(crate) fn classify(&self, from: Option<SceneRole>, to: Option<SceneRole>) -> EdgeStatus {
        let (Some(from), Some(to)) = (from, to) else {
            return EdgeStatus::Ok;
        };
        if from.stays_leaf() {
            return EdgeStatus::Forbidden;
        }
        if self
            .forbidden_edges()
            .contains(&RoleDependency::new(from, to))
        {
            return EdgeStatus::Forbidden;
        }
        let allow_list = match from {
            SceneRole::Primary => self.primary_can_depend_on(),
            SceneRole::Module => self.module_can_depend_on(),
            SceneRole::Secondary | SceneRole::Debug | SceneRole::Archive | SceneRole::Raw => &[],
        };
        if allow_list.is_empty() || allow_list.contains(&to) {
            EdgeStatus::Ok
        } else {
            EdgeStatus::Warning
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy() -> GraphDependencyPolicy {
        GraphDependencyPolicy::default()
            .with_primary_can_depend_on([SceneRole::Module, SceneRole::Secondary])
            .with_module_can_depend_on([SceneRole::Module, SceneRole::Raw])
            .forbid(SceneRole::Primary, SceneRole::Debug)
            .forbid(SceneRole::Module, SceneRole::Primary)
    }

    #[test]
    fn forbidden_pair_is_forbidden() {
        let s = policy().classify(Some(SceneRole::Module), Some(SceneRole::Primary));
        assert_eq!(s, EdgeStatus::Forbidden);
    }

    #[test]
    fn allowed_dependency_is_ok() {
        let s = policy().classify(Some(SceneRole::Primary), Some(SceneRole::Module));
        assert_eq!(s, EdgeStatus::Ok);
    }

    #[test]
    fn out_of_allow_list_is_warning() {
        // primary may depend on module/secondary, but not raw
        let s = policy().classify(Some(SceneRole::Primary), Some(SceneRole::Raw));
        assert_eq!(s, EdgeStatus::Warning);
    }

    #[test]
    fn unassigned_endpoint_is_ok() {
        let s = policy().classify(None, Some(SceneRole::Raw));
        assert_eq!(s, EdgeStatus::Ok);
    }

    #[test]
    fn raw_is_a_leaf_without_a_forbidden_pair_per_role() {
        let policy = GraphDependencyPolicy::default();
        assert!(
            policy
                .forbidden_edges()
                .iter()
                .all(|edge| edge.from != SceneRole::Raw),
            "a leaf is a role predicate, not one forbidden pair per target"
        );
        for role in SceneRole::ALL {
            assert_eq!(
                policy.classify(Some(SceneRole::Raw), Some(role)),
                EdgeStatus::Forbidden,
                "raw -> {role:?}"
            );
        }
    }

    #[test]
    fn the_shipped_policy_classifies_every_role_pair() {
        let policy = GraphDependencyPolicy::default();
        for from in SceneRole::ALL {
            for to in SceneRole::ALL {
                assert_eq!(
                    policy.classify(Some(from), Some(to)),
                    shipped_status(from, to),
                    "{from:?} -> {to:?}"
                );
            }
        }
    }

    #[test]
    fn new_stores_allow_lists_and_one_copy_of_a_forbidden_pair() {
        let pair = RoleDependency::new(SceneRole::Primary, SceneRole::Raw);
        let policy =
            GraphDependencyPolicy::new([SceneRole::Module], std::iter::empty(), [pair, pair]);
        assert_eq!(policy.primary_can_depend_on(), &[SceneRole::Module]);
        assert!(policy.module_can_depend_on().is_empty());
        assert_eq!(policy.forbidden_edges(), &[pair]);
        assert_eq!(
            policy.classify(Some(SceneRole::Primary), Some(SceneRole::Raw)),
            EdgeStatus::Forbidden
        );
    }

    #[test]
    fn forbid_leaves_a_pair_that_is_already_present() {
        let policy =
            GraphDependencyPolicy::new(std::iter::empty(), std::iter::empty(), std::iter::empty())
                .forbid(SceneRole::Module, SceneRole::Primary);
        let again = policy.forbid(SceneRole::Module, SceneRole::Primary);
        assert_eq!(
            again.forbidden_edges(),
            &[RoleDependency::new(SceneRole::Module, SceneRole::Primary)]
        );
    }

    /// The pairs SceneDeck ships, written out so the allow-lists and the leaf
    /// predicate cannot drift from the table Doctor and the Graph page share.
    fn shipped_status(from: SceneRole, to: SceneRole) -> EdgeStatus {
        use EdgeStatus::{Forbidden, Ok, Warning};
        use SceneRole::{Archive, Debug, Module, Primary, Raw, Secondary};
        match (from, to) {
            (Raw, _) => Forbidden,
            (Primary, Debug) => Forbidden,
            (Primary, Raw) => Warning,
            (Module, Primary) => Forbidden,
            (Secondary | Debug | Archive, _) | (Primary | Module, _) => Ok,
        }
    }
}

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
#[derive(Debug, Clone, Eq, PartialEq)]
pub(crate) struct GraphDependencyPolicy {
    /// Roles that Primary scenes may depend on without warning.
    pub(crate) primary_can_depend_on: Vec<SceneRole>,
    /// Roles that Module scenes may depend on without warning.
    pub(crate) module_can_depend_on: Vec<SceneRole>,
    /// Role pairs that are always invalid.
    pub(crate) forbidden_edges: Vec<RoleDependency>,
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
    pub(crate) fn scene_architecture_defaults() -> Self {
        Self {
            primary_can_depend_on: vec![
                SceneRole::Primary,
                SceneRole::Secondary,
                SceneRole::Module,
                SceneRole::Archive,
            ],
            module_can_depend_on: vec![
                SceneRole::Secondary,
                SceneRole::Module,
                SceneRole::Raw,
                SceneRole::Debug,
                SceneRole::Archive,
            ],
            forbidden_edges: vec![
                RoleDependency::new(SceneRole::Primary, SceneRole::Debug),
                RoleDependency::new(SceneRole::Module, SceneRole::Primary),
                RoleDependency::new(SceneRole::Raw, SceneRole::Primary),
                RoleDependency::new(SceneRole::Raw, SceneRole::Secondary),
                RoleDependency::new(SceneRole::Raw, SceneRole::Module),
                RoleDependency::new(SceneRole::Raw, SceneRole::Raw),
                RoleDependency::new(SceneRole::Raw, SceneRole::Debug),
                RoleDependency::new(SceneRole::Raw, SceneRole::Archive),
            ],
        }
    }

    /// Set the Primary-scene allow-list.
    pub(crate) fn primary_can_depend_on(
        mut self,
        roles: impl IntoIterator<Item = SceneRole>,
    ) -> Self {
        self.primary_can_depend_on = roles.into_iter().collect();
        self
    }

    /// Set the Module-scene allow-list.
    pub(crate) fn module_can_depend_on(
        mut self,
        roles: impl IntoIterator<Item = SceneRole>,
    ) -> Self {
        self.module_can_depend_on = roles.into_iter().collect();
        self
    }

    /// Add one forbidden role pair to the policy.
    pub(crate) fn forbid(mut self, from: SceneRole, to: SceneRole) -> Self {
        let edge = RoleDependency::new(from, to);
        if !self.forbidden_edges.contains(&edge) {
            self.forbidden_edges.push(edge);
        }
        self
    }

    /// Classify the dependency edge `from → to`.
    ///
    /// Resolution order:
    /// 1. An unassigned endpoint can't be checked → `Ok`.
    /// 2. An explicit forbidden pair → `Forbidden`.
    /// 3. A non-empty allow-list for the source role that doesn't list the
    ///    target role → `Warning`. An empty list means no constraint.
    /// 4. Otherwise → `Ok`.
    pub(crate) fn classify(&self, from: Option<SceneRole>, to: Option<SceneRole>) -> EdgeStatus {
        let (Some(from), Some(to)) = (from, to) else {
            return EdgeStatus::Ok;
        };
        if self
            .forbidden_edges
            .contains(&RoleDependency::new(from, to))
        {
            return EdgeStatus::Forbidden;
        }
        let allow_list = match from {
            SceneRole::Primary => self.primary_can_depend_on.as_slice(),
            SceneRole::Module => self.module_can_depend_on.as_slice(),
            _ => &[],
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
            .primary_can_depend_on([SceneRole::Module, SceneRole::Secondary])
            .module_can_depend_on([SceneRole::Module, SceneRole::Raw])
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
}

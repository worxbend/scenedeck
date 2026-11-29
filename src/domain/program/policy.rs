//! Which scene roles may nest which: the scene graph dependency policy.

use crate::domain::program::role::SceneRole;

/// Typed role dependency rule.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct RoleDependency {
    /// Parent scene role.
    pub from: SceneRole,
    /// Nested child scene role.
    pub to: SceneRole,
}

impl RoleDependency {
    /// Build a typed role dependency rule.
    pub const fn new(from: SceneRole, to: SceneRole) -> Self {
        Self { from, to }
    }
}

/// Graph validation policy used by Doctor and the Graph page.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GraphDependencyPolicy {
    /// Roles that Primary scenes may depend on without warning.
    pub primary_can_depend_on: Vec<SceneRole>,
    /// Roles that Module scenes may depend on without warning.
    pub module_can_depend_on: Vec<SceneRole>,
    /// Role pairs that are always invalid.
    pub forbidden_edges: Vec<RoleDependency>,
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
    pub fn scene_architecture_defaults() -> Self {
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
    pub fn primary_can_depend_on(mut self, roles: impl IntoIterator<Item = SceneRole>) -> Self {
        self.primary_can_depend_on = roles.into_iter().collect();
        self
    }

    /// Set the Module-scene allow-list.
    pub fn module_can_depend_on(mut self, roles: impl IntoIterator<Item = SceneRole>) -> Self {
        self.module_can_depend_on = roles.into_iter().collect();
        self
    }

    /// Add one forbidden role pair to the policy.
    pub fn forbid(mut self, from: SceneRole, to: SceneRole) -> Self {
        let edge = RoleDependency::new(from, to);
        if !self.forbidden_edges.contains(&edge) {
            self.forbidden_edges.push(edge);
        }
        self
    }
}

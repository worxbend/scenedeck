//! Doctor: scene architecture rules over the inventory, curation and graph.
//!
//! Rules return unlocalized `DoctorFinding`s in a stable order; the UI words
//! them only after that sort.

use crate::domain::curation::show_curation::SceneRegistrySnapshot;
use crate::domain::diagnostics::diagnostic::{
    DiagnosticSeverity, DoctorFinding, DoctorFindingKind, EdgeRule, NestedScene,
};
use crate::domain::kernel::identity::{SceneName, SceneRef};
use crate::domain::program::graph::{EdgeStatus, SceneGraph};
use crate::domain::program::role::SceneRole;
use crate::domain::program::scene::SceneInventory;

/// Evaluate all rules without consulting localization or display labels.
///
/// Most severe first. Ties keep rule order, then traversal order: OBS
/// inventory order for scene coverage, scene-name order for registry entries
/// and graph parents, and OBS nesting order for children within a parent.
pub(crate) fn evaluate(
    inventory: &SceneInventory,
    registry: &SceneRegistrySnapshot,
    graph: &SceneGraph,
) -> Vec<DoctorFinding> {
    let mut findings = Vec::new();
    check_role_coverage(inventory, registry, &mut findings);
    check_stale_entries(inventory, registry, &mut findings);
    check_protected_switchable(inventory, registry, &mut findings);
    check_edges(inventory, registry, graph, &mut findings);
    check_cycles(inventory, graph, &mut findings);
    findings.sort_by_key(|finding| std::cmp::Reverse(finding.severity));
    findings
}

/// Every OBS scene should have a role assigned.
fn check_role_coverage(
    inventory: &SceneInventory,
    registry: &SceneRegistrySnapshot,
    findings: &mut Vec<DoctorFinding>,
) {
    for scene in &inventory.scenes {
        if !registry.contains_scene(&scene.id) {
            findings.push(DoctorFinding {
                severity: DiagnosticSeverity::Warning,
                scene: referenced_scene(&scene.id, inventory),
                kind: DoctorFindingKind::NoRole,
            });
        }
    }
}

/// Registry entries that no longer exist in OBS.
fn check_stale_entries(
    inventory: &SceneInventory,
    registry: &SceneRegistrySnapshot,
    findings: &mut Vec<DoctorFinding>,
) {
    for scene_name in registry.missing_scenes(inventory) {
        findings.push(DoctorFinding {
            severity: DiagnosticSeverity::Info,
            scene: referenced_scene(scene_name, inventory),
            kind: DoctorFindingKind::StaleEntry,
        });
    }
}

/// Protected scenes should not be in a live-switchable role.
fn check_protected_switchable(
    inventory: &SceneInventory,
    registry: &SceneRegistrySnapshot,
    findings: &mut Vec<DoctorFinding>,
) {
    for (name, metadata) in registry.scenes() {
        if metadata.protected && metadata.role.is_live_switchable() {
            findings.push(DoctorFinding {
                severity: DiagnosticSeverity::Warning,
                scene: referenced_scene(name, inventory),
                kind: DoctorFindingKind::ProtectedSwitchable {
                    role: metadata.role,
                },
            });
        }
    }
}

/// Structural rules between connected scenes, based on their roles.
fn check_edges(
    inventory: &SceneInventory,
    registry: &SceneRegistrySnapshot,
    graph: &SceneGraph,
    findings: &mut Vec<DoctorFinding>,
) {
    let policy = registry.graph_policy();
    for edge in graph.classify_edges(|parent, child| {
        policy.classify(registry.scene_role(parent), registry.scene_role(child))
    }) {
        if let Some(finding) =
            edge_finding(inventory, registry, edge.parent, edge.child, edge.status)
        {
            findings.push(finding);
        }
    }
}

/// Detect circular scene references (A nests B … nests A).
fn check_cycles(inventory: &SceneInventory, graph: &SceneGraph, findings: &mut Vec<DoctorFinding>) {
    for edge in graph.cycle_edges() {
        findings.push(DoctorFinding {
            severity: DiagnosticSeverity::Error,
            scene: referenced_scene(edge.parent, inventory),
            kind: DoctorFindingKind::Cycle {
                nested: nested_scene(edge.child, inventory),
            },
        });
    }
}

/// A scene reference carrying the OBS uuid when the inventory still lists it.
fn referenced_scene(name: &SceneName, inventory: &SceneInventory) -> SceneRef {
    SceneRef {
        name: name.as_str().to_owned(),
        uuid: inventory
            .scenes
            .iter()
            .find(|scene| &scene.id == name)
            .and_then(|scene| scene.uuid.clone()),
    }
}

fn nested_scene(child: &SceneName, inventory: &SceneInventory) -> NestedScene {
    NestedScene {
        child: referenced_scene(child, inventory),
    }
}

/// Retain the existing role/status precedence, including custom-policy fallbacks.
fn edge_finding(
    inventory: &SceneInventory,
    registry: &SceneRegistrySnapshot,
    parent: &SceneName,
    child: &SceneName,
    status: EdgeStatus,
) -> Option<DoctorFinding> {
    if status == EdgeStatus::Ok {
        return None;
    }
    // `GraphDependencyPolicy::classify` returns `Ok` for an unassigned endpoint.
    let parent_role = registry.scene_role(parent)?;
    let child_role = registry.scene_role(child)?;
    let rule = edge_rule(parent_role, child_role, status);
    Some(DoctorFinding {
        severity: rule.severity(),
        scene: referenced_scene(parent, inventory),
        kind: DoctorFindingKind::Edge {
            nested: nested_scene(child, inventory),
            rule,
        },
    })
}

fn edge_rule(parent_role: SceneRole, child_role: SceneRole, status: EdgeStatus) -> EdgeRule {
    match (parent_role, child_role, status) {
        (SceneRole::Primary, SceneRole::Debug, EdgeStatus::Forbidden) => EdgeRule::PrimaryDebug,
        (SceneRole::Primary, SceneRole::Raw, EdgeStatus::Warning) => EdgeRule::PrimaryRaw,
        (SceneRole::Module, SceneRole::Primary, EdgeStatus::Forbidden) => EdgeRule::ModulePrimary,
        (SceneRole::Raw, _, EdgeStatus::Forbidden) => EdgeRule::RawNests,
        (_, _, EdgeStatus::Forbidden) => EdgeRule::Forbidden,
        _ => EdgeRule::OutsidePolicy,
    }
}

#[cfg(test)]
mod tests;

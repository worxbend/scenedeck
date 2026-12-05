//! Doctor: scene architecture rules over the inventory, curation and graph.
//!
//! Rules return unlocalized `DoctorFinding`s in a stable order; the UI words
//! them only after that sort.

use crate::domain::curation::snapshot::SceneRegistrySnapshot;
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
mod tests {
    use super::*;
    use std::collections::hash_map::RandomState;
    use std::collections::{BTreeMap, HashMap};

    use crate::domain::program::scene::Scene;
    use crate::domain::{
        curation::snapshot::SceneMetadata,
        program::policy::{GraphDependencyPolicy, RoleDependency},
    };

    fn scene(id: &str) -> Scene {
        Scene {
            uuid: None,
            id: id.into(),
        }
    }

    fn metadata(role: SceneRole) -> SceneMetadata {
        SceneMetadata {
            role,
            tags: Vec::new(),
            protected: false,
        }
    }

    fn registry(
        entries: impl IntoIterator<Item = (&'static str, SceneRole)>,
    ) -> SceneRegistrySnapshot {
        SceneRegistrySnapshot::new(
            entries
                .into_iter()
                .map(|(name, role)| (name.into(), metadata(role)))
                .collect(),
            Default::default(),
        )
    }

    fn name_ref(name: &str) -> SceneRef {
        SceneRef {
            name: name.to_owned(),
            uuid: None,
        }
    }

    fn finding(
        severity: DiagnosticSeverity,
        scene: &str,
        kind: DoctorFindingKind,
    ) -> DoctorFinding {
        DoctorFinding {
            severity,
            scene: name_ref(scene),
            kind,
        }
    }

    fn edge(rule: EdgeRule, child: &str) -> DoctorFindingKind {
        DoctorFindingKind::Edge {
            nested: NestedScene {
                child: name_ref(child),
            },
            rule,
        }
    }

    fn cycle(child: &str) -> DoctorFindingKind {
        DoctorFindingKind::Cycle {
            nested: NestedScene {
                child: name_ref(child),
            },
        }
    }

    fn classified_edge(
        parent: &str,
        parent_role: Option<SceneRole>,
        child: &str,
        child_role: Option<SceneRole>,
        status: EdgeStatus,
    ) -> Option<DoctorFinding> {
        let mut entries = BTreeMap::new();
        if let Some(role) = parent_role {
            entries.insert(parent.into(), metadata(role));
        }
        if let Some(role) = child_role {
            entries.insert(child.into(), metadata(role));
        }
        let registry = SceneRegistrySnapshot::new(entries, GraphDependencyPolicy::default());
        let inventory = SceneInventory {
            scenes: [scene(parent), scene(child)].into(),
            ..Default::default()
        };
        edge_finding(
            &inventory,
            &registry,
            &SceneName::from(parent),
            &SceneName::from(child),
            status,
        )
    }

    #[test]
    fn pure_rule_result_retains_scene_and_typed_role_without_localizing() {
        let inventory = SceneInventory {
            scenes: vec![scene("Protected")],
            ..Default::default()
        };
        let registry = SceneRegistrySnapshot::new(
            BTreeMap::from([(
                "Protected".into(),
                SceneMetadata {
                    protected: true,
                    ..metadata(SceneRole::Primary)
                },
            )]),
            Default::default(),
        );
        assert_eq!(
            evaluate(&inventory, &registry, &SceneGraph::default()),
            vec![DoctorFinding {
                severity: DiagnosticSeverity::Warning,
                scene: name_ref("Protected"),
                kind: DoctorFindingKind::ProtectedSwitchable {
                    role: SceneRole::Primary
                },
            }]
        );
    }

    #[test]
    fn coverage_stale_and_protected_keep_rule_order() {
        let inventory = SceneInventory {
            scenes: ["Missing Z", "Missing A", "Protected"].map(scene).into(),
            ..Default::default()
        };
        let registry = SceneRegistrySnapshot::new(
            BTreeMap::from([
                (
                    "Protected".into(),
                    SceneMetadata {
                        protected: true,
                        ..metadata(SceneRole::Primary)
                    },
                ),
                ("Stale".into(), metadata(SceneRole::Raw)),
            ]),
            Default::default(),
        );
        assert_eq!(
            evaluate(&inventory, &registry, &SceneGraph::default()),
            vec![
                finding(
                    DiagnosticSeverity::Warning,
                    "Missing Z",
                    DoctorFindingKind::NoRole
                ),
                finding(
                    DiagnosticSeverity::Warning,
                    "Missing A",
                    DoctorFindingKind::NoRole
                ),
                finding(
                    DiagnosticSeverity::Warning,
                    "Protected",
                    DoctorFindingKind::ProtectedSwitchable {
                        role: SceneRole::Primary
                    }
                ),
                finding(
                    DiagnosticSeverity::Info,
                    "Stale",
                    DoctorFindingKind::StaleEntry
                ),
            ]
        );
    }

    #[test]
    fn edge_rules_preserve_precedence_severity_and_literal_arguments() {
        use DiagnosticSeverity::{Error, Warning};
        use EdgeStatus::Forbidden;
        use SceneRole::{Debug, Module, Primary, Raw, Secondary};
        let child = "Child <&> 日本語";
        for (parent_role, child_role, status, severity, kind) in [
            (
                Primary,
                Debug,
                Forbidden,
                Error,
                edge(EdgeRule::PrimaryDebug, child),
            ),
            (
                Primary,
                Raw,
                EdgeStatus::Warning,
                Warning,
                edge(EdgeRule::PrimaryRaw, child),
            ),
            (
                Module,
                Primary,
                Forbidden,
                Error,
                edge(EdgeRule::ModulePrimary, child),
            ),
            (
                Raw,
                Module,
                Forbidden,
                Error,
                edge(EdgeRule::RawNests, child),
            ),
            (
                Secondary,
                Debug,
                Forbidden,
                Error,
                edge(EdgeRule::Forbidden, child),
            ),
            (
                Primary,
                Raw,
                Forbidden,
                Error,
                edge(EdgeRule::Forbidden, child),
            ),
            (
                Primary,
                Debug,
                EdgeStatus::Warning,
                Warning,
                edge(EdgeRule::OutsidePolicy, child),
            ),
            (
                Module,
                Raw,
                EdgeStatus::Warning,
                Warning,
                edge(EdgeRule::OutsidePolicy, child),
            ),
        ] {
            assert_eq!(
                classified_edge(
                    "Parent <&>",
                    Some(parent_role),
                    child,
                    Some(child_role),
                    status
                ),
                Some(finding(severity, "Parent <&>", kind))
            );
        }
        assert!(classified_edge("P", Some(Primary), "C", Some(Module), EdgeStatus::Ok).is_none());
        assert!(classified_edge("P", None, "C", Some(Module), Forbidden).is_none());
        assert!(classified_edge("P", Some(Primary), "C", None, EdgeStatus::Warning).is_none());
    }

    #[test]
    fn custom_policy_controls_fallbacks_and_stable_severity_sort() {
        let inventory = SceneInventory {
            scenes: ["P", "D", "R", "M"].map(scene).into(),
            ..Default::default()
        };
        let registry = SceneRegistrySnapshot::new(
            [
                ("P", SceneRole::Primary),
                ("D", SceneRole::Debug),
                ("R", SceneRole::Raw),
                ("M", SceneRole::Module),
            ]
            .into_iter()
            .map(|(name, role)| (name.into(), metadata(role)))
            .collect(),
            GraphDependencyPolicy {
                primary_can_depend_on: vec![SceneRole::Module],
                module_can_depend_on: vec![],
                forbidden_edges: vec![RoleDependency::new(SceneRole::Primary, SceneRole::Raw)],
            },
        );
        let mut graph = SceneGraph::default();
        for child in ["D", "R", "M", "Unknown"] {
            graph.insert_edge("P".into(), child.into());
        }
        assert_eq!(
            evaluate(&inventory, &registry, &graph),
            vec![
                finding(
                    DiagnosticSeverity::Error,
                    "P",
                    edge(EdgeRule::Forbidden, "R")
                ),
                finding(
                    DiagnosticSeverity::Warning,
                    "P",
                    edge(EdgeRule::OutsidePolicy, "D")
                ),
            ]
        );
    }

    #[test]
    fn self_cycle_and_disconnected_cycles_keep_representative_order() {
        let mut graph = SceneGraph::default();
        graph.insert_edge("Self".into(), "Self".into());
        graph.insert_edge("A".into(), "B".into());
        graph.insert_edge("A".into(), "B".into());
        graph.insert_edge("B".into(), "A".into());
        graph.insert_edge("C".into(), "D".into());
        graph.insert_edge("D".into(), "C".into());
        let registry = registry(["A", "B", "C", "D", "Self"].map(|name| (name, SceneRole::Module)));
        let inventory = SceneInventory {
            scenes: ["A", "B", "C", "D", "Self"].map(scene).into(),
            ..Default::default()
        };
        let expected = [
            ("A", "B"),
            ("B", "A"),
            ("C", "D"),
            ("D", "C"),
            ("Self", "Self"),
        ]
        .map(|(parent, child)| finding(DiagnosticSeverity::Error, parent, cycle(child)));
        assert_eq!(evaluate(&inventory, &registry, &graph), expected);
    }

    #[test]
    fn empty_and_assigned_non_switchable_protected_scenes_have_no_findings() {
        assert!(evaluate(
            &SceneInventory::default(),
            &SceneRegistrySnapshot::default(),
            &SceneGraph::default()
        )
        .is_empty());
        for role in SceneRole::ALL {
            for protected in [false, true] {
                let inventory = SceneInventory {
                    scenes: vec![scene("Scene")],
                    ..Default::default()
                };
                let registry = SceneRegistrySnapshot::new(
                    BTreeMap::from([(
                        "Scene".into(),
                        SceneMetadata {
                            protected,
                            ..metadata(role)
                        },
                    )]),
                    Default::default(),
                );
                let expected = if protected && role == SceneRole::Primary {
                    vec![finding(
                        DiagnosticSeverity::Warning,
                        "Scene",
                        DoctorFindingKind::ProtectedSwitchable { role },
                    )]
                } else {
                    vec![]
                };
                assert_eq!(
                    evaluate(&inventory, &registry, &SceneGraph::default()),
                    expected
                );
            }
        }
    }

    /// Collect `entries` through a map with its own hash seed, so iteration
    /// order differs between calls the way it differs between launches.
    fn freshly_seeded<V>(
        entries: impl IntoIterator<Item = (&'static str, V)>,
    ) -> HashMap<SceneName, V> {
        let mut map = HashMap::with_hasher(RandomState::new());
        map.extend(entries.into_iter().map(|(id, value)| (id.into(), value)));
        map
    }

    #[test]
    fn registry_ties_follow_scene_id_order_for_any_hash_seed() {
        let names = ["Zulu", "Alpha", "Mike", "Bravo", "Yankee", "Charlie"];
        let by_id = ["Alpha", "Bravo", "Charlie", "Mike", "Yankee", "Zulu"];
        let expected: Vec<_> = by_id
            .map(|name| {
                finding(
                    DiagnosticSeverity::Warning,
                    name,
                    DoctorFindingKind::ProtectedSwitchable {
                        role: SceneRole::Primary,
                    },
                )
            })
            .into_iter()
            .chain(by_id.map(|name| {
                finding(
                    DiagnosticSeverity::Info,
                    name,
                    DoctorFindingKind::StaleEntry,
                )
            }))
            .collect();
        for _launch in 0..2 {
            let protected_primaries = freshly_seeded(names.map(|name| {
                (
                    name,
                    SceneMetadata {
                        protected: true,
                        ..metadata(SceneRole::Primary)
                    },
                )
            }));
            let registry = SceneRegistrySnapshot::new(
                protected_primaries.into_iter().collect(),
                Default::default(),
            );
            assert_eq!(
                evaluate(
                    &SceneInventory::default(),
                    &registry,
                    &SceneGraph::default()
                ),
                expected
            );
        }
    }

    #[test]
    fn edge_ties_follow_parent_id_then_obs_child_order_for_any_hash_seed() {
        let parents = ["P6", "P1", "P4", "P2", "P5", "P3"];
        let registry = registry(
            parents
                .map(|parent| (parent, SceneRole::Primary))
                .into_iter()
                .chain([("D1", SceneRole::Debug), ("D2", SceneRole::Debug)]),
        );
        let inventory = SceneInventory {
            scenes: parents.into_iter().chain(["D1", "D2"]).map(scene).collect(),
            ..Default::default()
        };
        let expected: Vec<_> = ["P1", "P2", "P3", "P4", "P5", "P6"]
            .into_iter()
            .flat_map(|parent| {
                ["D2", "D1"].map(|child| {
                    finding(
                        DiagnosticSeverity::Error,
                        parent,
                        edge(EdgeRule::PrimaryDebug, child),
                    )
                })
            })
            .collect();
        for _launch in 0..2 {
            let edges =
                freshly_seeded(parents.map(|parent| (parent, vec!["D2".into(), "D1".into()])));
            let graph = SceneGraph::from_edges(edges);
            assert_eq!(evaluate(&inventory, &registry, &graph), expected);
        }
    }

    #[test]
    fn default_policy_flags_each_original_edge_example() {
        for (parent, child, severity, kind) in [
            (
                SceneRole::Module,
                SceneRole::Primary,
                DiagnosticSeverity::Error,
                edge(EdgeRule::ModulePrimary, "C"),
            ),
            (
                SceneRole::Primary,
                SceneRole::Raw,
                DiagnosticSeverity::Warning,
                edge(EdgeRule::PrimaryRaw, "C"),
            ),
            (
                SceneRole::Raw,
                SceneRole::Module,
                DiagnosticSeverity::Error,
                edge(EdgeRule::RawNests, "C"),
            ),
            (
                SceneRole::Primary,
                SceneRole::Debug,
                DiagnosticSeverity::Error,
                edge(EdgeRule::PrimaryDebug, "C"),
            ),
        ] {
            let registry = registry([("P", parent), ("C", child)]);
            let inventory = SceneInventory {
                scenes: ["P", "C"].map(scene).into(),
                ..Default::default()
            };
            let graph = SceneGraph::from_edges([("P".into(), vec!["C".into()])]);
            assert_eq!(
                evaluate(&inventory, &registry, &graph),
                vec![finding(severity, "P", kind)]
            );
        }
    }
}

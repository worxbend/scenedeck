//! Forwarder kept for one commit: the Doctor rules now live in
//! `domain::diagnostics::doctor`; `run` words their findings.

use crate::domain::curation::snapshot::SceneRegistrySnapshot;
use crate::domain::diagnostics::diagnostic::Diagnostic;
use crate::domain::diagnostics::doctor;
use crate::domain::program::graph::SceneGraph;
use crate::domain::program::scene::SceneInventory;
use crate::services::doctor_format::format_finding;

/// Runs scene architecture diagnostics over domain state.
pub struct DoctorService;

impl DoctorService {
    /// Return localized diagnostics sorted most-severe first.
    pub fn run(
        inventory: &SceneInventory,
        registry: &SceneRegistrySnapshot,
        graph: &SceneGraph,
    ) -> Vec<Diagnostic> {
        doctor::evaluate(inventory, registry, graph)
            .into_iter()
            .map(format_finding)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::curation::snapshot::SceneMetadata;
    use crate::domain::diagnostics::diagnostic::DiagnosticSeverity;
    use crate::domain::program::role::SceneRole;
    use crate::domain::program::scene::Scene;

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

    #[test]
    fn flags_module_depending_on_primary() {
        let inventory = SceneInventory {
            scenes: vec![scene("Mod"), scene("Main")],
            current_id: None,
            previous_id: None,
        };
        let registry = registry([("Mod", SceneRole::Module), ("Main", SceneRole::Primary)]);

        let mut graph = SceneGraph::default();
        graph.edges.insert("Mod".into(), vec!["Main".into()]);

        let diags = DoctorService::run(&inventory, &registry, &graph);
        assert!(diags.iter().any(|d| d.severity == DiagnosticSeverity::Error
            && d.message.contains("inverting the hierarchy")));
    }

    #[test]
    fn flags_primary_depending_on_raw_from_shared_policy() {
        let inventory = SceneInventory {
            scenes: vec![scene("Main"), scene("Camera")],
            current_id: None,
            previous_id: None,
        };
        let registry = registry([("Main", SceneRole::Primary), ("Camera", SceneRole::Raw)]);

        let mut graph = SceneGraph::default();
        graph.edges.insert("Main".into(), vec!["Camera".into()]);

        let diags = DoctorService::run(&inventory, &registry, &graph);
        assert!(diags
            .iter()
            .any(|d| d.severity == DiagnosticSeverity::Warning
                && d.message.contains("directly wraps a Raw source")));
    }

    #[test]
    fn flags_raw_scene_with_nested_child_from_shared_policy() {
        let inventory = SceneInventory {
            scenes: vec![scene("Camera"), scene("Overlay")],
            current_id: None,
            previous_id: None,
        };
        let registry = registry([("Camera", SceneRole::Raw), ("Overlay", SceneRole::Module)]);

        let mut graph = SceneGraph::default();
        graph.edges.insert("Camera".into(), vec!["Overlay".into()]);

        let diags = DoctorService::run(&inventory, &registry, &graph);
        assert!(diags.iter().any(|d| d.severity == DiagnosticSeverity::Error
            && d.message.contains("Raw scene nests another scene")));
    }

    #[test]
    fn detects_cycle() {
        let inventory = SceneInventory {
            scenes: vec![scene("A"), scene("B")],
            current_id: None,
            previous_id: None,
        };
        let registry = registry([("A", SceneRole::Module), ("B", SceneRole::Module)]);

        let mut graph = SceneGraph::default();
        graph.edges.insert("A".into(), vec!["B".into()]);
        graph.edges.insert("B".into(), vec!["A".into()]);

        let diags = DoctorService::run(&inventory, &registry, &graph);
        assert!(diags
            .iter()
            .any(|d| d.message.contains("Circular scene reference")));
    }
}

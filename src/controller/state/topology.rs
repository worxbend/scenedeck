//! How complete the bound collection's scene-graph topology is.

use super::AppState;
use crate::domain::program::graph::SceneGraph;

/// Completeness of the current collection's topology, independent of edge count.
/// The OBS adapter fails a scan if any scene/group cannot be read completely.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum TopologyStatus {
    #[default]
    Missing,
    Loading,
    Ready,
    Failed(String),
}

impl AppState {
    pub fn set_topology_loading(&mut self) {
        self.scene_graph = SceneGraph::default();
        self.topology_status = TopologyStatus::Loading;
    }

    pub fn set_topology_ready(&mut self, graph: SceneGraph) {
        self.scene_graph = graph;
        self.topology_status = TopologyStatus::Ready;
    }

    pub fn set_topology_failed(&mut self, message: String) {
        self.scene_graph = SceneGraph::default();
        self.topology_status = TopologyStatus::Failed(message);
    }
}

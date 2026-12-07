//! Directed scene dependency graph types.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::domain::kernel::identity::SceneName;

/// Result of validating a single dependency edge against the role rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EdgeStatus {
    /// Edge satisfies the rules.
    Ok,
    /// Edge is allowed but discouraged (e.g. `primary → raw`).
    Warning,
    /// Edge is explicitly forbidden (e.g. `module → primary`).
    Forbidden,
}

impl EdgeStatus {
    /// Display order for graph summary chips.
    pub(crate) const SUMMARY_ORDER: [Self; 3] = [Self::Ok, Self::Warning, Self::Forbidden];

    /// Index of this status in [`Self::SUMMARY_ORDER`].
    pub(crate) const fn summary_index(self) -> usize {
        match self {
            Self::Ok => Self::order_index(Self::Ok),
            Self::Warning => Self::order_index(Self::Warning),
            Self::Forbidden => Self::order_index(Self::Forbidden),
        }
    }

    /// Position of `status` in [`Self::SUMMARY_ORDER`].
    const fn order_index(status: Self) -> usize {
        let mut index = 0;
        while index < Self::SUMMARY_ORDER.len() {
            if Self::SUMMARY_ORDER[index] as u8 == status as u8 {
                return index;
            }
            index += 1;
        }
        panic!("EdgeStatus missing from SUMMARY_ORDER")
    }
}

/// One edge that lies on a cycle. `parent` nests `child`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct CycleEdge<'a> {
    pub(crate) parent: &'a SceneName,
    pub(crate) child: &'a SceneName,
}

/// One dependency edge plus the policy status of its endpoint roles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ClassifiedEdge<'a> {
    pub(crate) parent: &'a SceneName,
    pub(crate) child: &'a SceneName,
    pub(crate) status: EdgeStatus,
}

/// How many dependency edges have each [`EdgeStatus`], in summary-chip order.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EdgeTally {
    counts: [usize; EdgeStatus::SUMMARY_ORDER.len()],
}

impl EdgeTally {
    /// Count one more edge of `status`.
    pub(crate) fn record(&mut self, status: EdgeStatus) {
        self.counts[status.summary_index()] += 1;
    }

    /// How many edges of `status` were recorded.
    pub(crate) const fn count(self, status: EdgeStatus) -> usize {
        self.counts[status.summary_index()]
    }
}

/// Directed dependency graph of OBS scenes.
///
/// An edge `A → [B, C]` means scene A contains B and C as nested scene
/// sources.  Used by the Graph page and the Doctor rule engine.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct SceneGraph {
    /// Adjacency list keyed by parent scene name. Parents iterate in
    /// scene-name order; each child list keeps the nesting order OBS reported.
    edges: BTreeMap<SceneName, Vec<SceneName>>,
}

impl SceneGraph {
    /// A graph of each parent's children, in nesting order. A parent listed
    /// twice keeps its last list.
    pub(crate) fn from_edges(edges: impl IntoIterator<Item = (SceneName, Vec<SceneName>)>) -> Self {
        Self {
            edges: edges.into_iter().collect(),
        }
    }

    /// Each parent with its children, parents in scene-name order.
    pub(crate) fn edges(&self) -> impl Iterator<Item = (&SceneName, &[SceneName])> {
        self.edges
            .iter()
            .map(|(parent, children)| (parent, children.as_slice()))
    }

    /// Whether no scene nests another.
    pub(crate) fn is_empty(&self) -> bool {
        self.edges.is_empty()
    }

    /// Direct children of `scene`.
    pub(crate) fn children(&self, scene: &str) -> &[SceneName] {
        self.edges.get(scene).map(Vec::as_slice).unwrap_or(&[])
    }

    /// One representative cyclic edge per scene, using a linear iterative SCC
    /// pass followed by deterministic report sorting. No scene depth uses call stack.
    pub(crate) fn cycle_edges(&self) -> Vec<CycleEdge<'_>> {
        let reverse = self.reverse_adjacency();
        let order = self.finish_order(reverse.keys().copied());
        let components = Components::new(order, &reverse);
        let mut cycles: Vec<_> = self
            .edges
            .iter()
            .filter_map(|(parent, children)| {
                let child = children
                    .iter()
                    .find(|child| components.cyclic(parent, child))?;
                Some(CycleEdge { parent, child })
            })
            .collect();
        cycles.sort_unstable();
        cycles
    }

    /// Each dependency edge with the status `status_of` assigns its endpoints.
    ///
    /// Parents stay in scene-name order and children stay in OBS nesting
    /// order, including a repeated child. Callers pass the curation policy,
    /// which this graph does not import.
    pub(crate) fn classify_edges<'a>(
        &'a self,
        mut status_of: impl FnMut(&SceneName, &SceneName) -> EdgeStatus,
    ) -> Vec<ClassifiedEdge<'a>> {
        let mut classified = Vec::new();
        for (parent, children) in self.edges() {
            for child in children {
                classified.push(ClassifiedEdge {
                    parent,
                    child,
                    status: status_of(parent, child),
                });
            }
        }
        classified
    }

    /// The parents of every scene that appears in an edge, as either end.
    fn reverse_adjacency(&self) -> HashMap<&str, Vec<&str>> {
        let mut reverse: HashMap<&str, Vec<&str>> = HashMap::new();
        for (parent, children) in &self.edges {
            reverse.entry(parent).or_default();
            for child in children {
                reverse.entry(child).or_default().push(parent);
            }
        }
        reverse
    }

    /// Every scene reachable from `roots`, in depth-first finishing order.
    fn finish_order<'a>(&'a self, roots: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
        let mut visited = HashSet::new();
        let mut order = Vec::new();
        for root in roots {
            let mut stack = vec![(root, false)];
            while let Some((node, finished)) = stack.pop() {
                if finished {
                    order.push(node);
                    continue;
                }
                if !visited.insert(node) {
                    continue;
                }
                stack.push((node, true));
                stack.extend(
                    self.children(node)
                        .iter()
                        .rev()
                        .map(|child| (child.as_str(), false)),
                );
            }
        }
        order
    }
}

#[cfg(test)]
impl SceneGraph {
    /// Record that `parent` nests `child`, after the children it already has.
    pub(crate) fn insert_edge(&mut self, parent: SceneName, child: SceneName) {
        self.edges.entry(parent).or_default().push(child);
    }
}

/// Strongly connected components: the component of each scene and the size
/// of each component.
struct Components<'a> {
    of: HashMap<&'a str, usize>,
    sizes: Vec<usize>,
}

impl<'a> Components<'a> {
    /// Walk the reverse edges from each scene in reverse finishing order.
    fn new(order: Vec<&'a str>, reverse: &HashMap<&'a str, Vec<&'a str>>) -> Self {
        let mut of = HashMap::new();
        let mut sizes = Vec::new();
        for root in order.into_iter().rev() {
            if of.contains_key(root) {
                continue;
            }
            let id = sizes.len();
            let mut size = 0;
            let mut stack = vec![root];
            while let Some(node) = stack.pop() {
                if of.contains_key(node) {
                    continue;
                }
                of.insert(node, id);
                size += 1;
                stack.extend(reverse[node].iter().copied());
            }
            sizes.push(size);
        }
        Self { of, sizes }
    }

    /// Whether the edge `parent → child` lies on a cycle.
    fn cyclic(&self, parent: &str, child: &str) -> bool {
        let id = self.of[parent];
        self.of[child] == id && (self.sizes[id] > 1 || child == parent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edge_tally_indexes_statuses_in_summary_order() {
        let mut tally = EdgeTally::default();
        tally.record(EdgeStatus::Warning);
        tally.record(EdgeStatus::Warning);
        tally.record(EdgeStatus::Forbidden);
        let expected = [0, 2, 1];
        for (index, status) in EdgeStatus::SUMMARY_ORDER.into_iter().enumerate() {
            assert_eq!(status.summary_index(), index);
            assert_eq!(tally.count(status), expected[index]);
        }
    }

    #[test]
    fn iterative_components_handle_long_chains_and_disconnected_cycles() {
        let mut graph = SceneGraph::default();
        for index in 0..20_000 {
            graph.insert_edge(index.to_string().into(), (index + 1).to_string().into());
        }
        assert!(graph.cycle_edges().is_empty());
        graph.insert_edge("20000".into(), "19999".into());
        graph.insert_edge("Self".into(), "Self".into());
        graph.insert_edge("A".into(), "B".into());
        graph.insert_edge("A".into(), "B".into());
        graph.insert_edge("B".into(), "A".into());
        assert_eq!(
            graph
                .cycle_edges()
                .iter()
                .map(|edge| (edge.parent.as_str(), edge.child.as_str()))
                .collect::<Vec<_>>(),
            vec![
                ("19999", "20000"),
                ("20000", "19999"),
                ("A", "B"),
                ("B", "A"),
                ("Self", "Self")
            ]
        );
    }

    #[test]
    fn components_match_reachability_reference_for_every_three_node_graph() {
        for mask in 0..(1 << 9) {
            let mut graph = SceneGraph::default();
            for parent in 0..3 {
                for child in 0..3 {
                    if mask & (1 << (parent * 3 + child)) != 0 {
                        graph.insert_edge(parent.to_string().into(), child.to_string().into());
                    }
                }
            }
            let expected: HashSet<&str> = graph
                .edges()
                .filter_map(|(parent, children)| {
                    children
                        .iter()
                        .any(|child| {
                            let mut visited = HashSet::new();
                            let mut pending = vec![child.as_str()];
                            while let Some(node) = pending.pop() {
                                if node == parent.as_str() {
                                    return true;
                                }
                                if visited.insert(node) {
                                    pending
                                        .extend(graph.children(node).iter().map(SceneName::as_str));
                                }
                            }
                            false
                        })
                        .then_some(parent.as_str())
                })
                .collect();
            let actual: HashSet<_> = graph
                .cycle_edges()
                .into_iter()
                .map(|edge| edge.parent.as_str())
                .collect();
            assert_eq!(actual, expected, "adjacency mask {mask}");
        }
    }
}

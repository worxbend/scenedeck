//! Bounded container enumeration: structural graphs flatten groups, while
//! usage inspection retains every path and its observed visibility.

use std::collections::HashSet;

use obws::requests::scenes::SceneId;
use obws::responses::scene_items::{SceneItem, SourceType};

use crate::domain::kernel::identity::{InputName, SceneName};
use crate::domain::program::graph::SceneGraph;
use crate::domain::workspace::source::{InventoryReadWarning, SceneItemId, SourceItem};
use crate::infra::error::{AppError, ObsRequestError};

use super::bounded::{collect_bounded_ordered, MAX_CONCURRENT_OBS_REQUESTS};
use super::client::ObsClient;
use super::error::{from_gate, from_gate_about, refused, warning_detail};

pub(super) const MAX_INSPECTED_ITEMS: usize = 4096;
const MAX_ROOT_SCENES: usize = 64;
const MAX_PATH_DEPTH: usize = 32;
const MAX_WARNING_SAMPLES: usize = 32;
/// Scene and group lists one graph scan runs together. Four leaves room on
/// the eight-slot request gate for other reads on the same socket.
const SCENE_GRAPH_LIST_CONCURRENCY: usize = 4;

/// One scene or group still to list while collecting source paths.
struct PathVisit {
    owner: SceneName,
    group: bool,
    path: Vec<SceneName>,
    ancestor_enabled: bool,
}

impl PathVisit {
    fn start(scene: &str) -> Self {
        let owner = SceneName::from(scene);
        Self {
            owner: owner.clone(),
            group: false,
            path: vec![owner],
            ancestor_enabled: true,
        }
    }

    fn descend(path: &[SceneName], owner: SceneName, group: bool, ancestor_enabled: bool) -> Self {
        let mut path = path.to_vec();
        path.push(owner.clone());
        Self {
            owner,
            group,
            path,
            ancestor_enabled,
        }
    }
}

fn recursion_stopped(path: &[SceneName], name: &str) -> InventoryReadWarning {
    InventoryReadWarning::RecursionStopped {
        path: format!("{} / {}", path.join(" / "), name),
    }
}

/// Work is charged before a request/inspection, including failed observations.
pub(super) struct ScanBudget {
    remaining: usize,
    containers: usize,
}

impl ScanBudget {
    pub(super) fn new(items: usize) -> Self {
        Self {
            remaining: items,
            containers: items.saturating_add(MAX_ROOT_SCENES),
        }
    }
    pub(super) fn inspect(&mut self, count: usize) -> Result<(), AppError> {
        self.remaining = self
            .remaining
            .checked_sub(count)
            .ok_or_else(|| refused(ObsRequestError::SOURCE_BUDGET))?;
        Ok(())
    }

    /// Charge at most `wanted` items that still fit. A shortfall is truncation,
    /// which the caller reports, so this does not fail.
    fn take(&mut self, wanted: usize) -> usize {
        let charged = wanted.min(self.remaining);
        self.remaining -= charged;
        charged
    }
    fn container(&mut self) -> Result<(), AppError> {
        self.containers = self
            .containers
            .checked_sub(1)
            .ok_or_else(|| refused(ObsRequestError::CONTAINER_BUDGET))?;
        Ok(())
    }
}

#[derive(Default)]
struct ScanWarnings {
    samples: Vec<InventoryReadWarning>,
    omitted: usize,
}
impl ScanWarnings {
    fn push(&mut self, warning: InventoryReadWarning) {
        if self.samples.len() < MAX_WARNING_SAMPLES {
            self.samples.push(warning);
        } else {
            self.omitted += 1;
        }
    }

    fn container_unavailable(&mut self, path: &[SceneName], error: &AppError) {
        self.push(InventoryReadWarning::ContainerUnavailable {
            path: path.join(" / "),
            detail: error.to_string(),
        });
    }
    fn finish(mut self) -> Vec<InventoryReadWarning> {
        if self.omitted > 0 {
            self.samples
                .push(InventoryReadWarning::Omitted(self.omitted));
        }
        self.samples
    }
}

impl ObsClient {
    pub(super) async fn list_scene(&self, owner: &str) -> Result<Vec<SceneItem>, AppError> {
        self.request(self.inner.scene_items().list(SceneId::Name(owner)))
            .await
            .map_err(|error| from_gate_about("GetSceneItemList", owner, error))
    }

    pub(super) async fn list_group(&self, owner: &str) -> Result<Vec<SceneItem>, AppError> {
        self.request(self.inner.scene_items().list_group(SceneId::Name(owner)))
            .await
            .map_err(|error| from_gate_about("GetGroupSceneItemList", owner, error))
    }

    /// Structural scene edges include disabled groups, flattened into the owning
    /// scene. Groups are containers, not scene-role endpoints. Any failed or
    /// over-budget read fails the graph rather than publishing a partial graph.
    ///
    /// Sibling containers are listed four at a time, one nesting level at a
    /// time. Children stay in OBS item order, so a reply that arrives early
    /// cannot move ahead of an earlier container.
    pub(crate) async fn get_scene_graph(
        &self,
        scene_names: &[SceneName],
    ) -> Result<SceneGraph, AppError> {
        let mut budget = ScanBudget::new(MAX_INSPECTED_ITEMS);
        let mut roots: Vec<RootEdges> = scene_names.iter().cloned().map(RootEdges::new).collect();
        let mut wave = root_wave(&roots);
        while !wave.is_empty() {
            let listed = self.list_graph_wave(&mut budget, &wave).await?;
            wave = next_group_wave(&mut roots, &wave, listed, &mut budget)?;
        }
        Ok(SceneGraph::from_edges(
            roots
                .into_iter()
                .filter(|root| !root.children.is_empty())
                .map(|root| (root.scene, root.children)),
        ))
    }

    async fn list_graph_wave(
        &self,
        budget: &mut ScanBudget,
        wave: &[ListedContainer],
    ) -> Result<Vec<Vec<SceneItem>>, AppError> {
        for _ in wave {
            budget.container()?;
        }
        // Own each container inside its future. A future that borrows the
        // wave item is not one type, so the scan cannot be spawned.
        collect_bounded_ordered(
            wave.iter().cloned(),
            SCENE_GRAPH_LIST_CONCURRENCY,
            |container| async move {
                if container.group {
                    self.list_group(&container.owner).await
                } else {
                    self.list_scene(&container.owner).await
                }
            },
        )
        .await
    }

    pub(super) async fn scan_source_items(
        &self,
        scene: &str,
        limit: usize,
    ) -> (Vec<SourceItem>, Vec<InventoryReadWarning>) {
        let mut budget = ScanBudget::new(limit);
        let mut warnings = ScanWarnings::default();
        let items = self
            .scan_source_paths(scene, &mut budget, &mut warnings)
            .await;
        (items, warnings.finish())
    }

    /// Path-local ancestors preserve repeated usages without following cycles.
    async fn scan_source_paths(
        &self,
        scene: &str,
        budget: &mut ScanBudget,
        warnings: &mut ScanWarnings,
    ) -> Vec<SourceItem> {
        let mut result = Vec::new();
        let mut pending = vec![PathVisit::start(scene)];
        while let Some(PathVisit {
            owner,
            group,
            path,
            ancestor_enabled,
        }) = pending.pop()
        {
            if budget.remaining == 0 || budget.container().is_err() {
                warnings.push(InventoryReadWarning::InventoryTruncated);
                break;
            }
            let items = match if group {
                self.list_group(&owner).await
            } else {
                self.list_scene(&owner).await
            } {
                Ok(items) => items,
                Err(error) => {
                    warnings.container_unavailable(&path, &error);
                    continue;
                }
            };
            let count = budget.take(items.len());
            if count < items.len() {
                warnings.push(InventoryReadWarning::InventoryTruncated);
            }
            let observed = collect_bounded_ordered(
                items.into_iter().take(count),
                MAX_CONCURRENT_OBS_REQUESTS,
                |item| async {
                    let visibility = self
                        .read_visibility(&owner, &item.source_name, item.id)
                        .await;
                    Ok::<_, std::convert::Infallible>((item, visibility))
                },
            )
            .await
            .unwrap_or_else(|never| match never {});
            for (item, visibility) in observed {
                let (item_id, enabled) = match visibility {
                    Ok(visibility) => visibility,
                    Err(warning) => {
                        warnings.push(warning);
                        continue;
                    }
                };
                let is_scene = item.source_type == SourceType::Scene;
                let is_group = item.is_group.unwrap_or(false);
                result.push(SourceItem {
                    owner: owner.clone(),
                    item_id,
                    input: item.source_name.clone(),
                    kind: item.input_kind,
                    path: path.clone(),
                    enabled,
                    ancestor_enabled,
                    is_group,
                    is_scene,
                });
                if is_scene {
                    let child = SceneName::from(item.source_name.as_str());
                    if path.contains(&child) || path.len() >= MAX_PATH_DEPTH {
                        warnings.push(recursion_stopped(&path, &item.source_name));
                    } else {
                        let child_enabled = ancestor_enabled && enabled;
                        pending.push(PathVisit::descend(&path, child, is_group, child_enabled));
                    }
                }
            }
        }
        result
    }

    /// Whether the item is enabled in `owner`, or the warning detail for why
    /// that is unknown. An id OBS could never address fails before any request.
    async fn read_visibility(
        &self,
        owner: &SceneName,
        item: &str,
        raw_id: i64,
    ) -> Result<(SceneItemId, bool), InventoryReadWarning> {
        let Some(item_id) = SceneItemId::parse(raw_id) else {
            return Err(InventoryReadWarning::InvalidItemId {
                owner: owner.to_string(),
                item: item.to_owned(),
                id: raw_id,
            });
        };
        match self
            .request(
                self.inner
                    .scene_items()
                    .enabled(SceneId::Name(owner), item_id.get()),
            )
            .await
        {
            Ok(enabled) => Ok((item_id, enabled)),
            Err(error) => Err(InventoryReadWarning::VisibilityUnavailable {
                owner: owner.to_string(),
                item: item.to_owned(),
                detail: warning_detail(&error),
            }),
        }
    }

    /// All usage paths, including disabled ancestors. Failures and truncation
    /// remain visible; attempted work is shared across roots, not output length.
    pub(crate) async fn get_source_usage(
        &self,
        input: &InputName,
    ) -> Result<(Vec<SourceItem>, Vec<InventoryReadWarning>), AppError> {
        self.source_usage_with_limit(input, MAX_INSPECTED_ITEMS)
            .await
    }

    pub(super) async fn source_usage_with_limit(
        &self,
        input: &str,
        limit: usize,
    ) -> Result<(Vec<SourceItem>, Vec<InventoryReadWarning>), AppError> {
        let scenes = self
            .request(self.inner.scenes().list())
            .await
            .map_err(|error| from_gate("GetSceneList", error))?;
        let mut result = Vec::new();
        let mut warnings = ScanWarnings::default();
        let mut budget = ScanBudget::new(limit);
        // Same order as map_scenes: sceneIndex 0 is the bottom of the switcher.
        for (index, scene) in scenes.scenes.into_iter().rev().enumerate() {
            if index >= MAX_ROOT_SCENES || budget.remaining == 0 {
                warnings.push(InventoryReadWarning::UsagePartial {
                    scenes: MAX_ROOT_SCENES,
                    items: limit,
                });
                break;
            }
            let items = self
                .scan_source_paths(&scene.id.name, &mut budget, &mut warnings)
                .await;
            result.extend(items.into_iter().filter(|item| item.input == input));
        }
        Ok((result, warnings.finish()))
    }
}

/// One scene's flattened children. `groups` are containers already queued.
struct RootEdges {
    scene: SceneName,
    groups: HashSet<String>,
    children: Vec<SceneName>,
    seen_children: HashSet<String>,
}

impl RootEdges {
    fn new(scene: SceneName) -> Self {
        Self {
            scene,
            groups: HashSet::new(),
            children: Vec::new(),
            seen_children: HashSet::new(),
        }
    }
}

/// One scene or group whose item list belongs to `root`.
#[derive(Clone)]
struct ListedContainer {
    root: usize,
    owner: String,
    group: bool,
}

fn root_wave(roots: &[RootEdges]) -> Vec<ListedContainer> {
    roots
        .iter()
        .enumerate()
        .map(|(root, edges)| ListedContainer {
            root,
            owner: edges.scene.to_string(),
            group: false,
        })
        .collect()
}

/// Record this wave in input order and return the next level of groups.
fn next_group_wave(
    roots: &mut [RootEdges],
    wave: &[ListedContainer],
    listed: Vec<Vec<SceneItem>>,
    budget: &mut ScanBudget,
) -> Result<Vec<ListedContainer>, AppError> {
    let mut nested = Vec::new();
    for (container, items) in wave.iter().zip(listed) {
        budget.inspect(items.len())?;
        nested.extend(nested_groups(roots, container, items));
    }
    Ok(nested)
}

fn nested_groups(
    roots: &mut [RootEdges],
    container: &ListedContainer,
    items: Vec<SceneItem>,
) -> Vec<ListedContainer> {
    let root_index = container.root;
    let root = &mut roots[root_index];
    let mut nested = Vec::new();
    for item in items {
        if item.source_type != SourceType::Scene {
            continue;
        }
        if item.is_group == Some(true) {
            if root.groups.insert(item.source_name.clone()) {
                nested.push(ListedContainer {
                    root: root_index,
                    owner: item.source_name,
                    group: true,
                });
            }
        } else if root.seen_children.insert(item.source_name.clone()) {
            root.children.push(item.source_name.into());
        }
    }
    nested
}

#[cfg(test)]
mod tests;

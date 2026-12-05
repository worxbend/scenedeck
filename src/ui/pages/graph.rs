//! Graph page — scene dependency visualisation.
//!
//! Renders the OBS scene dependency graph as a scrollable canvas.  Each scene
//! is drawn as a node and each nested-scene dependency is drawn as a directed
//! edge.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use crate::fl;
use adw::prelude::*;
use gtk4::{
    Align, Box as GtkBox, Button, DrawingArea, GestureDrag, Image, Label, Orientation, PolicyType,
    ScrolledWindow,
};

use crate::domain::curation::snapshot::SceneRegistrySnapshot;
use crate::domain::kernel::identity::SceneName;
use crate::domain::program::graph::{ClassifiedEdge, EdgeStatus, EdgeTally, SceneGraph};
use crate::domain::program::role::SceneRole;
use crate::domain::program::scene::SceneInventory;
use crate::infra::i18n::LANGUAGE_LOADER;
use crate::presentation::{program, LocalizedLabel};
use crate::ui::markup;
use crate::ui::navigation::NavigationContext;
use crate::ui::presenters::graph::{edge_status_css_class, edge_status_icon_name, topology_notice};
use crate::ui::widgets::status_page::status_page;

mod draw;

use draw::draw_canvas;

const NODE_WIDTH: f64 = 190.0;
const NODE_HEIGHT: f64 = 74.0;
const NODE_RADIUS: f64 = 8.0;
const LAYER_GAP: f64 = 270.0;
const ROW_GAP: f64 = 124.0;
const CANVAS_PADDING: f64 = 88.0;
const GRID_STEP: f64 = 48.0;

pub(crate) fn build(nav: NavigationContext) -> (gtk4::Widget, Rc<dyn Fn()>) {
    let read_nav = nav.clone();
    crate::ui::stateful_page(
        "graph-page",
        true,
        move || {
            let state = read_nav.state.borrow();
            (
                state.workspace.epoch.get(),
                state.config.language,
                state
                    .scene_inventory
                    .scenes
                    .iter()
                    .map(|s| s.id.clone())
                    .collect::<Vec<_>>(),
                state.scene_graph.clone(),
                state.registry.snapshot(),
                state.show_registry.status.clone(),
                state.topology_status.clone(),
            )
        },
        move |container| {
            populate(container, &nav);
        },
    )
}

fn populate(container: &GtkBox, nav: &NavigationContext) {
    let (graph, inventory, topology_status) = {
        let state = nav.state.borrow();
        (
            state.scene_graph.clone(),
            state.scene_inventory.clone(),
            state.topology_status.clone(),
        )
    };

    if let Some((title, description)) = topology_notice(&topology_status).or_else(|| {
        crate::ui::persist::registry_availability_message(nav)
            .map(|message| (fl!(LANGUAGE_LOADER, "workspace-curation-title"), message))
    }) {
        container.append(&status_page("view-grid-symbolic", &title, &description));
        return;
    }

    if graph.is_empty() && inventory.scenes.is_empty() {
        container.append(&status_page(
            "view-grid-symbolic",
            &fl!(LANGUAGE_LOADER, "topology-empty-title"),
            &fl!(LANGUAGE_LOADER, "topology-empty-description"),
        ));
        return;
    }

    let registry = nav.state.borrow().registry.snapshot();
    let classified = classify(&graph, &registry);
    let model = GraphModel::build(&graph, &inventory, &registry, &classified);
    let edge_summary = model.edge_summary;
    let model = Rc::new(RefCell::new(model));

    let page = GtkBox::builder()
        .orientation(Orientation::Vertical)
        .spacing(12)
        .margin_top(24)
        .margin_bottom(24)
        .margin_start(24)
        .margin_end(24)
        .vexpand(true)
        .hexpand(true)
        .build();

    let header = GtkBox::builder()
        .orientation(Orientation::Horizontal)
        .spacing(8)
        .hexpand(true)
        .build();

    let title = Label::builder()
        .label(fl!(LANGUAGE_LOADER, "graph-page-title"))
        .xalign(0.0)
        .hexpand(true)
        .valign(Align::Center)
        .build();
    title.add_css_class("heading");
    header.append(&title);
    header.append(&build_edge_summary(edge_summary));

    let reset_btn = Button::builder()
        .icon_name("view-refresh-symbolic")
        .tooltip_text(fl!(LANGUAGE_LOADER, "graph-reset-tooltip"))
        .valign(Align::Center)
        .build();
    header.append(&reset_btn);
    page.append(&header);
    let scenes = listed_scenes(&graph, &inventory, &registry);
    page.append(&build_relationships(&scenes, &classified));

    let canvas = DrawingArea::builder()
        .content_width(model.borrow().content_width as i32)
        .content_height(model.borrow().content_height as i32)
        .vexpand(true)
        .hexpand(true)
        .build();
    canvas.add_css_class("graph-canvas");
    canvas.set_focusable(true);
    canvas.set_draw_func({
        let model = model.clone();
        move |_, ctx, width, height| {
            draw_canvas(ctx, width, height, &model.borrow());
        }
    });

    reset_btn.connect_clicked({
        let model = model.clone();
        let canvas = canvas.downgrade();
        let graph = graph.clone();
        let inventory = inventory.clone();
        let registry = registry.clone();
        move |_| {
            let Some(canvas) = canvas.upgrade() else {
                return;
            };
            let updated =
                GraphModel::build(&graph, &inventory, &registry, &classify(&graph, &registry));
            canvas.set_content_width(updated.content_width as i32);
            canvas.set_content_height(updated.content_height as i32);
            model.replace(updated);
            canvas.queue_draw();
        }
    });

    install_drag_controller(&canvas, &model);

    let scroll = ScrolledWindow::builder()
        .vexpand(true)
        .hexpand(true)
        .hscrollbar_policy(PolicyType::Automatic)
        .vscrollbar_policy(PolicyType::Automatic)
        .child(&canvas)
        .build();
    page.append(&scroll);
    container.append(&page);
}

fn install_drag_controller(canvas: &DrawingArea, model: &Rc<RefCell<GraphModel>>) {
    let drag = GestureDrag::new();
    drag.set_button(0);

    let target = Rc::new(RefCell::new(None));
    let start_node_x = Rc::new(Cell::new(0.0));
    let start_node_y = Rc::new(Cell::new(0.0));

    drag.connect_drag_begin({
        let model = model.clone();
        let target = target.clone();
        let start_node_x = start_node_x.clone();
        let start_node_y = start_node_y.clone();
        move |_, x, y| {
            let hit = model.borrow().hit_test(x, y);
            target.replace(hit);

            if let Some(node_idx) = hit {
                let node = &model.borrow().nodes[node_idx];
                start_node_x.set(node.x);
                start_node_y.set(node.y);
            }
        }
    });

    drag.connect_drag_update({
        let model = model.clone();
        let canvas = canvas.downgrade();
        let target = target.clone();
        let start_node_x = start_node_x.clone();
        let start_node_y = start_node_y.clone();
        move |_, offset_x, offset_y| {
            let Some(canvas) = canvas.upgrade() else {
                return;
            };
            if let Some(node_idx) = *target.borrow() {
                let mut graph_model = model.borrow_mut();
                let max_x = (graph_model.content_width - NODE_WIDTH).max(0.0);
                let max_y = (graph_model.content_height - NODE_HEIGHT).max(0.0);

                if let Some(node) = graph_model.nodes.get_mut(node_idx) {
                    node.x = (start_node_x.get() + offset_x).clamp(0.0, max_x);
                    node.y = (start_node_y.get() + offset_y).clamp(0.0, max_y);
                }
                canvas.queue_draw();
            }
        }
    });

    canvas.add_controller(drag);
}

fn classify<'a>(
    graph: &'a SceneGraph,
    registry: &SceneRegistrySnapshot,
) -> Vec<ClassifiedEdge<'a>> {
    graph.classify_edges(|parent, child| {
        registry
            .graph_policy()
            .classify(registry.scene_role(parent), registry.scene_role(child))
    })
}

/// Inventory scenes, graph endpoints OBS still lists or never curated, and
/// missing curated scenes the graph still names.
fn listed_scenes(
    graph: &SceneGraph,
    inventory: &SceneInventory,
    registry: &SceneRegistrySnapshot,
) -> BTreeSet<SceneName> {
    let mut scenes: BTreeSet<SceneName> = inventory
        .scenes
        .iter()
        .map(|scene| scene.id.clone())
        .collect();
    for name in registry.missing_scenes(inventory) {
        if graph_mentions(graph, name) {
            scenes.insert(name.clone());
        }
    }
    for (parent, children) in graph.edges() {
        if !registry.contains_scene(parent) {
            scenes.insert(parent.clone());
        }
        for child in children {
            if !registry.contains_scene(child) {
                scenes.insert(child.clone());
            }
        }
    }
    scenes
}

fn graph_mentions(graph: &SceneGraph, name: &SceneName) -> bool {
    graph
        .edges()
        .any(|(parent, children)| parent == name || children.iter().any(|child| child == name))
}

fn build_relationships(
    scenes: &BTreeSet<SceneName>,
    classified: &[ClassifiedEdge<'_>],
) -> gtk4::Expander {
    let relationships = gtk4::Expander::builder()
        .label(fl!(LANGUAGE_LOADER, "graph-relationship-list"))
        .expanded(false)
        .build();
    let list = gtk4::ListBox::builder()
        .selection_mode(gtk4::SelectionMode::None)
        .build();
    list.add_css_class("boxed-list");
    for parent in scenes {
        let children: Vec<_> = classified
            .iter()
            .filter(|edge| edge.parent == parent)
            .collect();
        let row = markup::plain_expander_row().build();
        row.set_title(parent);
        if children.is_empty() {
            row.set_subtitle(&fl!(LANGUAGE_LOADER, "graph-no-dependencies"));
            row.set_enable_expansion(false);
        }
        for edge in children {
            let status = edge.status;
            let child_row = markup::plain_action_row().focusable(true).build();
            child_row.set_title(edge.child);
            child_row.set_subtitle(&status.label());
            let icon = Image::from_icon_name(edge_status_icon_name(status));
            icon.add_css_class(edge_status_css_class(status));
            child_row.add_prefix(&icon);
            row.add_row(&child_row);
        }
        list.append(&row);
    }
    let list_scroll = ScrolledWindow::builder()
        .max_content_height(260)
        .propagate_natural_height(true)
        .hscrollbar_policy(PolicyType::Never)
        .child(&list)
        .build();
    relationships.set_child(Some(&list_scroll));
    relationships
}

#[derive(Debug, Clone)]
struct GraphModel {
    nodes: Vec<GraphNode>,
    edges: Vec<GraphEdge>,
    edge_summary: EdgeTally,
    content_width: f64,
    content_height: f64,
}

impl GraphModel {
    fn build(
        graph: &SceneGraph,
        inventory: &SceneInventory,
        registry: &SceneRegistrySnapshot,
        classified: &[ClassifiedEdge<'_>],
    ) -> Self {
        let order = scene_order(inventory);
        let mut ids: Vec<SceneName> = listed_scenes(graph, inventory, registry)
            .into_iter()
            .collect();
        ids.sort_by(|left, right| {
            order
                .get(left)
                .unwrap_or(&usize::MAX)
                .cmp(order.get(right).unwrap_or(&usize::MAX))
                .then_with(|| left.cmp(right))
        });

        let index_by_id: HashMap<SceneName, usize> = ids
            .iter()
            .enumerate()
            .map(|(idx, id)| (id.clone(), idx))
            .collect();
        let drawn = drawn_edges(&index_by_id, classified);
        let edge_pairs: BTreeSet<_> = drawn.keys().copied().collect();
        let layers = compute_layers(ids.len(), &edge_pairs);
        let (nodes, max_layer, max_row) = place_nodes(ids, &layers, registry);
        let (edges, edge_summary) = tally_edges(&drawn);

        Self {
            nodes,
            edges,
            edge_summary,
            content_width: CANVAS_PADDING * 2.0 + NODE_WIDTH + max_layer as f64 * LAYER_GAP,
            content_height: CANVAS_PADDING * 2.0 + NODE_HEIGHT + max_row as f64 * ROW_GAP,
        }
    }

    fn hit_test(&self, x: f64, y: f64) -> Option<usize> {
        self.nodes
            .iter()
            .enumerate()
            .rev()
            .find(|(_, node)| node.contains(x, y))
            .map(|(idx, _)| idx)
    }
}

#[derive(Debug, Clone)]
struct GraphNode {
    label: String,
    role: Option<SceneRole>,
    x: f64,
    y: f64,
}

impl GraphNode {
    fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && x <= self.x + NODE_WIDTH && y >= self.y && y <= self.y + NODE_HEIGHT
    }

    fn center(&self) -> (f64, f64) {
        (self.x + NODE_WIDTH / 2.0, self.y + NODE_HEIGHT / 2.0)
    }
}

#[derive(Debug, Clone)]
struct GraphEdge {
    from: usize,
    to: usize,
    status: EdgeStatus,
}

fn drawn_edges(
    index_by_id: &HashMap<SceneName, usize>,
    classified: &[ClassifiedEdge<'_>],
) -> BTreeMap<(usize, usize), EdgeStatus> {
    let mut drawn = BTreeMap::new();
    for edge in classified {
        let Some(from) = index_by_id.get(edge.parent).copied() else {
            continue;
        };
        let Some(to) = index_by_id.get(edge.child).copied() else {
            continue;
        };
        drawn.entry((from, to)).or_insert(edge.status);
    }
    drawn
}

fn tally_edges(drawn: &BTreeMap<(usize, usize), EdgeStatus>) -> (Vec<GraphEdge>, EdgeTally) {
    let mut edge_summary = EdgeTally::default();
    let edges = drawn
        .iter()
        .map(|(&(from, to), &status)| {
            edge_summary.record(status);
            GraphEdge { from, to, status }
        })
        .collect();
    (edges, edge_summary)
}

fn place_nodes(
    ids: Vec<SceneName>,
    layers: &[usize],
    registry: &SceneRegistrySnapshot,
) -> (Vec<GraphNode>, usize, usize) {
    let mut layer_rows: HashMap<usize, usize> = HashMap::new();
    let mut max_layer = 0;
    let mut max_row = 0;
    let mut nodes = Vec::with_capacity(ids.len());
    for (idx, id) in ids.into_iter().enumerate() {
        let layer = layers[idx];
        let row = layer_rows.entry(layer).or_insert(0);
        max_layer = max_layer.max(layer);
        max_row = max_row.max(*row);
        let role = registry.scene_role(&id);
        nodes.push(GraphNode {
            label: id.into(),
            role,
            x: CANVAS_PADDING + layer as f64 * LAYER_GAP,
            y: CANVAS_PADDING + *row as f64 * ROW_GAP,
        });
        *row += 1;
    }
    (nodes, max_layer, max_row)
}

fn build_edge_summary(summary: EdgeTally) -> GtkBox {
    let root = GtkBox::builder()
        .orientation(Orientation::Horizontal)
        .spacing(10)
        .valign(Align::Center)
        .build();
    root.add_css_class("graph-status-summary");

    for status in EdgeStatus::SUMMARY_ORDER {
        root.append(&build_edge_summary_label(status, summary.count(status)));
    }

    root
}

fn build_edge_summary_label(status: EdgeStatus, count: usize) -> GtkBox {
    let root = GtkBox::builder()
        .orientation(Orientation::Horizontal)
        .spacing(4)
        .valign(Align::Center)
        .build();
    root.set_tooltip_text(Some(&program::edge_status_tooltip(status)));

    let icon = Image::from_icon_name(edge_status_icon_name(status));
    icon.add_css_class(edge_status_css_class(status));
    root.append(&icon);

    let summary = Label::builder()
        .label(fl!(
            LANGUAGE_LOADER,
            "graph-edge-summary-count",
            label = status.label(),
            count = count
        ))
        .valign(Align::Center)
        .build();
    summary.add_css_class("caption");
    summary.add_css_class(edge_status_css_class(status));
    root.append(&summary);

    root
}

fn scene_order(inventory: &SceneInventory) -> HashMap<SceneName, usize> {
    inventory
        .scenes
        .iter()
        .enumerate()
        .map(|(idx, scene)| (scene.id.clone(), idx))
        .collect()
}

fn compute_layers(node_count: usize, edges: &BTreeSet<(usize, usize)>) -> Vec<usize> {
    let mut incoming = vec![Vec::new(); node_count];
    for &(from, to) in edges {
        incoming[to].push(from);
    }

    // Iterative longest-path-over-parents with an explicit stack. The
    // recursive version this replaced walked one frame per edge along the
    // deepest dependency chain, which a pathologically nested OBS scene graph
    // could overflow; page layout has no business putting a recursion depth
    // limit on user data.
    let mut memo: Vec<Option<usize>> = vec![None; node_count];
    let mut on_stack = vec![false; node_count];

    for start in 0..node_count {
        if memo[start].is_some() {
            continue;
        }
        let mut stack = vec![start];
        while let Some(&idx) = stack.last() {
            if memo[idx].is_some() {
                stack.pop();
                continue;
            }
            on_stack[idx] = true;

            let mut unresolved = None;
            let mut depth = 0;
            for &parent in &incoming[idx] {
                if let Some(parent_depth) = memo[parent] {
                    depth = depth.max(parent_depth + 1);
                } else if on_stack[parent] {
                    // Cycle: the in-flight ancestor contributes depth zero,
                    // exactly as the recursive guard did.
                    depth = depth.max(1);
                } else {
                    unresolved = Some(parent);
                }
            }

            match unresolved {
                // Resolve one parent deeper; `idx` is revisited once the
                // stack above it unwinds.
                Some(parent) => stack.push(parent),
                None => {
                    memo[idx] = Some(depth);
                    on_stack[idx] = false;
                    stack.pop();
                }
            }
        }
    }

    memo.into_iter().map(|depth| depth.unwrap_or(0)).collect()
}

#[cfg(test)]
mod tests;

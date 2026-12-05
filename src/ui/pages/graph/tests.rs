use super::*;
use crate::infra::clock::Now;

use crate::domain::connection::status::ObsStatus;
use crate::domain::curation::snapshot::SceneMetadata;
use crate::domain::program::scene::Scene;

#[test]
#[ignore = "requires a native GTK display"]
fn native_graph_distinguishes_missing_empty_failed_and_reset_topology() {
    crate::ui::native_test!(|| {
        let (nav, _stack, _runtime, _events) = crate::ui::test_support::navigation();
        let container = GtkBox::new(Orientation::Vertical, 0);
        nav.state.borrow_mut().scene_inventory = inventory(["Main"]);
        populate(&container, &nav);
        assert!(page_text(container.upcast_ref()).contains("Scene topology not observed"));
        assert!(!page_text(container.upcast_ref()).contains("No nested scene dependencies"));
        nav.state.borrow_mut().scene_inventory = inventory([]);
        nav.state
            .borrow_mut()
            .set_topology_ready(SceneGraph::default());
        crate::ui::clear_children(&container);
        populate(&container, &nav);
        assert!(page_text(container.upcast_ref()).contains("No scenes observed"));
        {
            let mut state = nav.state.borrow_mut();
            state.scene_inventory = inventory(["Main"]);
            state.set_topology_ready(SceneGraph::default());
        }
        crate::ui::clear_children(&container);
        populate(&container, &nav);
        assert!(page_text(container.upcast_ref()).contains("Scene dependencies"));
        nav.state
            .borrow_mut()
            .set_topology_failed("Group <b>& read failed".into());
        crate::ui::clear_children(&container);
        populate(&container, &nav);
        let text = page_text(container.upcast_ref());
        assert!(text.contains("Scene topology could not be read"));
        assert!(text.contains("Group <b>& read failed"));
        assert!(!text.contains("No nested scene dependencies"));
        nav.state.borrow_mut().set_topology_loading();
        crate::ui::clear_children(&container);
        populate(&container, &nav);
        assert!(page_text(container.upcast_ref()).contains("Reading scene topology"));
        nav.state
            .borrow_mut()
            .set_topology_ready(SceneGraph::default());
        crate::ui::clear_children(&container);
        populate(&container, &nav);
        assert!(page_text(container.upcast_ref()).contains("Scene dependencies"));
        nav.state
            .borrow_mut()
            .invalidate_collection_runtime(Now::fixture(0));
        crate::ui::clear_children(&container);
        populate(&container, &nav);
        assert!(page_text(container.upcast_ref()).contains("Scene topology not observed"));
        nav.state
            .borrow_mut()
            .reset_obs_session(ObsStatus::Disconnected, Now::fixture(0));
        crate::ui::clear_children(&container);
        populate(&container, &nav);
        assert!(page_text(container.upcast_ref()).contains("Scene topology not observed"));
    });
}

fn page_text(widget: &gtk4::Widget) -> String {
    let mut text = widget
        .downcast_ref::<Label>()
        .map(|label| label.text().to_string())
        .unwrap_or_default();
    let mut child = widget.first_child();
    while let Some(widget) = child {
        text.push_str(&page_text(&widget));
        child = widget.next_sibling();
    }
    text
}

#[test]
#[ignore = "requires a native GTK display"]
fn native_graph_gesture_releases_its_canvas_and_model() {
    crate::ui::native_test!(|| {
        let model = Rc::new(RefCell::new(model_for(
            &SceneGraph::default(),
            &inventory(["Main"]),
            &registry([]),
        )));
        let weak_model = Rc::downgrade(&model);
        let canvas = DrawingArea::new();
        canvas.set_draw_func({
            let model = model.clone();
            move |_, ctx, width, height| draw_canvas(ctx, width, height, &model.borrow())
        });
        install_drag_controller(&canvas, &model);
        let weak_canvas = canvas.downgrade();
        drop(model);
        drop(canvas);
        assert!(weak_canvas.upgrade().is_none());
        assert!(weak_model.upgrade().is_none());
    });
}

#[test]
fn graph_model_counts_edge_statuses_from_registry_policy() {
    let graph = SceneGraph::from_edges([("Main".into(), vec!["Module".into(), "Raw".into()])]);
    let inventory = inventory(["Main", "Module", "Raw"]);
    let registry = registry([
        ("Main", SceneRole::Primary),
        ("Module", SceneRole::Module),
        ("Raw", SceneRole::Raw),
    ]);

    let model = model_for(&graph, &inventory, &registry);

    assert_eq!(model.edge_summary.count(EdgeStatus::Ok), 1);
    assert_eq!(model.edge_summary.count(EdgeStatus::Warning), 1);
    assert_eq!(model.edge_summary.count(EdgeStatus::Forbidden), 0);
}

#[test]
fn graph_model_keeps_isolated_scenes_with_no_edges() {
    let model = model_for(
        &SceneGraph::default(),
        &inventory(["Solo", "Other"]),
        &registry([]),
    );
    assert_eq!(
        model
            .nodes
            .iter()
            .map(|node| node.label.as_str())
            .collect::<Vec<_>>(),
        ["Solo", "Other"]
    );
    assert!(model.edges.is_empty());
    assert!(model.content_height.is_finite());
}

#[test]
fn compute_layers_handles_cycles_with_finite_depths() {
    let layers = compute_layers(2, &BTreeSet::from([(0, 1), (1, 0)]));

    assert_eq!(layers.len(), 2);
    assert!(layers.into_iter().all(|layer| layer <= 2));
}

fn model_for(
    graph: &SceneGraph,
    inventory: &SceneInventory,
    registry: &SceneRegistrySnapshot,
) -> GraphModel {
    GraphModel::build(graph, inventory, registry, &classify(graph, registry))
}

#[test]
fn canvas_draws_a_missing_scene_only_when_the_graph_names_it() {
    let graph = SceneGraph::from_edges([("Main".into(), vec!["Gone".into()])]);
    let inventory = inventory(["Main"]);
    let registry = registry([
        ("Main", SceneRole::Primary),
        ("Gone", SceneRole::Module),
        ("OnlyCurated", SceneRole::Archive),
    ]);
    assert_eq!(
        registry
            .missing_scenes(&inventory)
            .iter()
            .map(|name| name.as_str())
            .collect::<Vec<_>>(),
        ["Gone", "OnlyCurated"]
    );
    let labels: Vec<_> = model_for(&graph, &inventory, &registry)
        .nodes
        .iter()
        .map(|node| node.label.clone())
        .collect();
    assert!(labels.contains(&"Main".to_owned()));
    assert!(labels.contains(&"Gone".to_owned()));
    assert!(!labels.contains(&"OnlyCurated".to_owned()));
}

fn inventory<const N: usize>(ids: [&str; N]) -> SceneInventory {
    SceneInventory {
        scenes: ids
            .into_iter()
            .map(|id| Scene {
                uuid: None,
                id: id.into(),
            })
            .collect(),
        current_id: None,
        previous_id: None,
    }
}

fn registry<const N: usize>(roles: [(&str, SceneRole); N]) -> SceneRegistrySnapshot {
    SceneRegistrySnapshot::new(
        roles
            .into_iter()
            .map(|(scene_id, role)| {
                (
                    scene_id.into(),
                    SceneMetadata {
                        role,
                        tags: Vec::new(),
                        protected: false,
                    },
                )
            })
            .collect(),
        Default::default(),
    )
}

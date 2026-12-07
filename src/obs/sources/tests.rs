use std::time::Duration;

use super::*;
use crate::domain::test_support::workspace::scene_item_id;
use crate::obs::testing::scripted::{mock_client, unresponsive_client, ScriptedObs};
use crate::obs::testing::wire::{self, scene, scene_item, MockSocket, Reply};
use serde_json::json;

#[test]
fn warnings_keep_a_bounded_sample_and_count_the_rest() {
    let mut warnings = ScanWarnings::default();
    for _ in 0..MAX_WARNING_SAMPLES + 3 {
        warnings.push(InventoryReadWarning::InventoryTruncated);
    }
    let finished = warnings.finish();
    assert_eq!(finished.len(), MAX_WARNING_SAMPLES + 1);
    assert_eq!(finished.last(), Some(&InventoryReadWarning::Omitted(3)));
    assert!(ScanWarnings::default().finish().is_empty());
}

#[test]
fn budget_take_stops_at_the_remaining_items() {
    let mut budget = ScanBudget::new(2);
    assert_eq!(budget.take(0), 0);
    assert_eq!(budget.take(1), 1);
    assert_eq!(budget.take(5), 1);
    assert_eq!(budget.take(1), 0);
    assert!(budget.inspect(1).is_err());
}

#[test]
fn budget_charges_items_and_containers_separately() {
    let mut budget = ScanBudget::new(2);
    assert!(budget.inspect(2).is_ok());
    assert!(budget.inspect(1).is_err());
    for _ in 0..2 + MAX_ROOT_SCENES {
        assert!(budget.container().is_ok());
    }
    assert!(budget.container().is_err());
}

#[tokio::test]
async fn recursive_inventory_keeps_disabled_group_owner() {
    let (client, server) = mock_client(vec![
        ("GetSceneItemList", json!({"sceneItems":[{"sceneItemId":7,"sceneItemIndex":0,"sourceName":"Group","sourceType":"OBS_SOURCE_TYPE_SCENE","isGroup":true}]})),
        ("GetSceneItemEnabled", json!({"sceneItemEnabled":false})),
        ("GetGroupSceneItemList", json!({"sceneItems":[{"sceneItemId":9,"sceneItemIndex":0,"sourceName":"Mic","sourceType":"OBS_SOURCE_TYPE_INPUT","inputKind":"pulse_input_capture"}]})),
        ("GetSceneItemEnabled", json!({"sceneItemEnabled":true})),
    ]).await;
    let (items, warnings) = client.scan_source_items("Program", 4096).await;
    assert!(warnings.is_empty());
    assert_eq!(items.len(), 2);
    assert_eq!(items[1].owner, "Group");
    assert_eq!(items[1].item_id, scene_item_id(9));
    assert_eq!(items[1].path, ["Program", "Group"]);
    assert!(items[1].enabled);
    assert!(!items[1].ancestor_enabled);
    assert_eq!(server.finish().await.len(), 5);
}

#[tokio::test]
async fn source_inventory_budget_stops_extra_visibility_requests_and_reports_partial() {
    let (client, server) = mock_client(vec![
        ("GetSceneItemList", json!({"sceneItems":[
            {"sceneItemId":1,"sceneItemIndex":0,"sourceName":"First","sourceType":"OBS_SOURCE_TYPE_INPUT","inputKind":"image_source"},
            {"sceneItemId":2,"sceneItemIndex":1,"sourceName":"Second","sourceType":"OBS_SOURCE_TYPE_INPUT","inputKind":"image_source"}
        ]})),
        ("GetSceneItemEnabled", json!({"sceneItemEnabled":true})),
    ]).await;
    let (items, warnings) = client.scan_source_items("Program", 1).await;
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].input, "First");
    assert!(warnings.contains(&InventoryReadWarning::InventoryTruncated));
    assert_eq!(server.finish().await.len(), 3);
}

#[tokio::test]
async fn missing_nested_scene_reports_partial_coverage_without_losing_other_items() {
    let (client, server) = ScriptedObs::ordered(vec![
        ("GetSceneItemList", Reply::Ok(json!({"sceneItems":[
            {"sceneItemId":1,"sceneItemIndex":0,"sourceName":"Missing nested scene","sourceType":"OBS_SOURCE_TYPE_SCENE","isGroup":false},
            {"sceneItemId":2,"sceneItemIndex":1,"sourceName":"Sibling","sourceType":"OBS_SOURCE_TYPE_INPUT","inputKind":"image_source"}
        ]}))),
        ("GetSceneItemEnabled",Reply::Ok(json!({"sceneItemEnabled":true}))),
        ("GetSceneItemEnabled",Reply::Ok(json!({"sceneItemEnabled":true}))),
        ("GetSceneItemList",Reply::err(600)),
    ])
    .connect()
    .await;
    let (items, warnings) = client.scan_source_items("Program", 4096).await;
    assert_eq!(items.len(), 2);
    assert!(items.iter().any(|item| item.input == "Sibling"));
    assert_eq!(warnings.len(), 1);
    assert!(matches!(
        &warnings[0],
        InventoryReadWarning::ContainerUnavailable { path, .. } if path.contains("Missing nested scene")
    ));
    server.finish().await;
}

#[tokio::test]
async fn source_usage_walks_the_switcher_top_before_the_bottom() {
    let (client, server) = ScriptedObs::ordered(vec![
        (
            "GetSceneList",
            Reply::Ok(json!({
                "scenes": [scene("Bottom"), scene("Top")],
                "currentProgramSceneName": "Top",
                "currentProgramSceneUuid": "00000000-0000-0000-0000-000000000001"
            })),
        ),
        (
            "GetSceneItemList",
            Reply::Ok(json!({"sceneItems": [scene_item(1, "Mic")]})),
        ),
        (
            "GetSceneItemEnabled",
            Reply::Ok(json!({"sceneItemEnabled": true})),
        ),
        (
            "GetSceneItemList",
            Reply::Ok(json!({"sceneItems": [scene_item(2, "Mic")]})),
        ),
        (
            "GetSceneItemEnabled",
            Reply::Ok(json!({"sceneItemEnabled": true})),
        ),
    ])
    .connect()
    .await;
    let Ok((items, warnings)) = client.source_usage_with_limit("Mic", 8).await else {
        panic!("usage walk failed");
    };
    assert!(warnings.is_empty());
    let requests = server.finish().await;
    let listed: Vec<_> = requests
        .iter()
        .filter(|request| request["d"]["requestType"] == "GetSceneItemList")
        .map(
            |request| match request["d"]["requestData"]["sceneName"].as_str() {
                Some(name) => name,
                None => panic!("scene list names its scene"),
            },
        )
        .collect();
    assert_eq!(listed, ["Top", "Bottom"]);
    assert_eq!(items[0].path, ["Top"]);
    assert_eq!(items.len(), 2);
}

#[tokio::test]
async fn source_usage_shares_attempts_across_failure_heavy_roots() {
    let (client, server) = ScriptedObs::ordered(vec![
        ("GetSceneList", Reply::Ok(json!({"scenes":[scene("A"),scene("B"),scene("C")],"currentProgramSceneName":"A","currentProgramSceneUuid":"00000000-0000-0000-0000-000000000001"}))),
        ("GetSceneItemList", Reply::Ok(json!({"sceneItems":[scene_item(1,"Mic")]}))),
        ("GetSceneItemEnabled", Reply::err(702)),
        ("GetSceneItemList", Reply::Ok(json!({"sceneItems":[scene_item(2,"Mic")]}))),
        ("GetSceneItemEnabled", Reply::err(702)),
    ])
    .connect()
    .await;
    let (items, warnings) = client.source_usage_with_limit("Mic", 2).await.unwrap();
    assert!(items.is_empty());
    assert_eq!(
        warnings
            .iter()
            .filter(|w| matches!(w, InventoryReadWarning::VisibilityUnavailable { .. }))
            .count(),
        2
    );
    assert!(warnings.contains(&InventoryReadWarning::UsagePartial {
        scenes: 64,
        items: 2
    }));
    let requests = server.finish().await;
    assert_eq!(
        requests
            .iter()
            .filter(|r| r["d"]["requestType"] == "GetSceneItemEnabled")
            .count(),
        2
    );
}

#[tokio::test]
async fn source_budget_counts_failed_visibility_before_nested_cycle_scan() {
    let nested = json!({"sceneItemId":1,"sceneItemIndex":0,"sourceName":"Nested","sourceType":"OBS_SOURCE_TYPE_SCENE","isGroup":false});
    let (client, server) = ScriptedObs::ordered(vec![
        (
            "GetSceneItemList",
            Reply::Ok(json!({"sceneItems":[nested,scene_item(2,"Fail")]})),
        ),
        (
            "GetSceneItemEnabled",
            Reply::Ok(json!({"sceneItemEnabled":true})),
        ),
        ("GetSceneItemEnabled", Reply::err(702)),
    ])
    .connect()
    .await;
    let (items, warnings) = client.scan_source_items("Program", 2).await;
    assert_eq!(items.len(), 1);
    assert!(warnings.contains(&InventoryReadWarning::InventoryTruncated));
    assert_eq!(server.finish().await.len(), 4);
}

#[tokio::test]
async fn graph_flattens_groups_including_disabled_and_repeated_membership() {
    let (listener, port) = wire::listen().await;
    let server = tokio::spawn(async move {
        let mut socket = wire::accept(listener).await;
        serve_flattened_program(&mut socket).await
    });
    let (client, events) = crate::obs::testing::connect_loopback(port).await.unwrap();
    let graph = client
        .get_scene_graph(&["Program".into(), "Debug".into()])
        .await
        .unwrap();
    assert_eq!(graph.children("Program"), &["Debug"]);
    assert!(graph.edges().all(|(parent, _)| parent.as_str() != "Group"));
    drop(events);
    drop(client);
    // Both roots and one group list. No visibility read: disabled groups still
    // count, and a repeated group is not listed twice.
    assert_eq!(server.await.unwrap().len(), 3);
}

#[tokio::test]
async fn failed_group_lookup_never_publishes_complete_looking_graph() {
    let group = json!({"sceneItemId":1,"sceneItemIndex":0,"sourceName":"Group","sourceType":"OBS_SOURCE_TYPE_SCENE","isGroup":true});
    let (client, server) = ScriptedObs::ordered(vec![
        ("GetSceneItemList", Reply::Ok(json!({"sceneItems":[group]}))),
        ("GetGroupSceneItemList", Reply::err(702)),
    ])
    .connect()
    .await;
    assert!(client
        .get_scene_graph(&["Program".into()])
        .await
        .unwrap_err()
        .to_string()
        .contains("Group"));
    assert_eq!(server.finish().await.len(), 3);
}

#[tokio::test]
async fn failure_warning_samples_are_bounded_without_losing_omitted_count() {
    let items: Vec<_> = (0..40).map(|id| scene_item(id, "Failed")).collect();
    let mut script = vec![("GetSceneItemList", Reply::Ok(json!({"sceneItems":items})))];
    script.extend((0..40).map(|_| ("GetSceneItemEnabled", Reply::err(702))));
    let (client, server) = ScriptedObs::ordered(script).connect().await;
    let (items, warnings) = client.scan_source_items("Program", 40).await;
    assert!(items.is_empty());
    assert_eq!(warnings.len(), 33);
    assert_eq!(warnings.last(), Some(&InventoryReadWarning::Omitted(8)));
    assert_eq!(server.finish().await.len(), 42);
}

#[tokio::test]
async fn a_negative_scene_item_id_is_reported_without_a_visibility_read() {
    let (client, server) = ScriptedObs::ordered(vec![
        (
            "GetSceneItemList",
            Reply::Ok(json!({"sceneItems":[scene_item(-1,"Broken"),scene_item(2,"Camera")]})),
        ),
        (
            "GetSceneItemEnabled",
            Reply::Ok(json!({"sceneItemEnabled":true})),
        ),
    ])
    .connect()
    .await;
    let (items, warnings) = client.scan_source_items("Program", 4096).await;
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].input, "Camera");
    assert!(matches!(
        warnings.as_slice(),
        [InventoryReadWarning::InvalidItemId { item, id, .. }] if item == "Broken" && *id == -1
    ));
    let requests = server.finish().await;
    let visibility_reads: Vec<_> = requests
        .iter()
        .filter(|r| r["d"]["requestType"] == "GetSceneItemEnabled")
        .map(|r| r["d"]["requestData"]["sceneItemId"].clone())
        .collect();
    assert_eq!(visibility_reads, [json!(2)]);
}

#[tokio::test]
async fn scene_graph_keeps_group_child_order_when_later_groups_reply_first() {
    let (listener, port) = wire::listen().await;
    let server = tokio::spawn(async move {
        let mut socket = wire::accept(listener).await;
        serve_groups_replied_last_first(&mut socket).await;
    });
    let (client, _events) = crate::obs::testing::connect_loopback(port).await.unwrap();

    let graph = tokio::time::timeout(
        Duration::from_secs(2),
        client.get_scene_graph(&["Program".into()]),
    )
    .await
    .expect("graph scan timed out")
    .unwrap();

    assert_eq!(graph.children("Program"), &["S1", "S2", "S3"]);
    server.await.unwrap();
}

#[tokio::test]
async fn scene_graph_lists_at_most_four_containers_at_once() {
    let (client, mut seen, server) = unresponsive_client().await;
    let names: Vec<SceneName> = (0..8).map(|index| format!("Scene{index}").into()).collect();
    let scan = tokio::spawn(async move {
        let _ = client.get_scene_graph(&names).await;
    });

    let mut listed = 0usize;
    let saw_cap = tokio::time::timeout(Duration::from_secs(2), async {
        while listed < 4 {
            let request = seen.recv().await.expect("mock closed before four lists");
            if request["d"]["requestType"] == "GetSceneItemList" {
                listed += 1;
            }
        }
    })
    .await;
    assert!(saw_cap.is_ok(), "saw only {listed} in-flight scene lists");

    tokio::time::sleep(Duration::from_millis(100)).await;
    let mut extra = 0usize;
    while let Ok(request) = seen.try_recv() {
        if request["d"]["requestType"] == "GetSceneItemList" {
            extra += 1;
        }
    }
    assert_eq!(
        extra, 0,
        "graph scan listed more than four containers at once"
    );

    scan.abort();
    let _ = scan.await;
    let _ = tokio::time::timeout(Duration::from_secs(2), server).await;
}

/// Answers the root list, then the three group lists in reverse arrival order.
async fn serve_groups_replied_last_first(socket: &mut MockSocket) {
    answer_version(socket).await;
    let root = wire::read_json(socket).await;
    let groups = json!({"sceneItems": [
        scene_container(1, "G1", true),
        scene_container(2, "G2", true),
        scene_container(3, "G3", true)
    ]});
    wire::send_json(socket, &wire::response(&root, &Reply::Ok(groups))).await;

    let mut pending = Vec::new();
    while pending.len() < 3 {
        pending.push(
            tokio::time::timeout(Duration::from_secs(2), wire::next_request(socket))
                .await
                .expect("group lists were not in flight together")
                .expect("client closed before the group lists"),
        );
    }
    for request in pending.into_iter().rev() {
        let name = wire::request_data(&request)["sceneName"]
            .as_str()
            .expect("group list names its scene");
        let child = match name {
            "G1" => "S1",
            "G2" => "S2",
            "G3" => "S3",
            other => panic!("unexpected group {other}"),
        };
        let items = json!({"sceneItems": [scene_container(1, child, false)]});
        wire::send_json(socket, &wire::response(&request, &Reply::Ok(items))).await;
    }
}

async fn answer_version(socket: &mut MockSocket) {
    let version = wire::read_json(socket).await;
    wire::send_json(
        socket,
        &wire::response(&version, &Reply::Ok(wire::version(&["png"]))),
    )
    .await;
}

/// Program nests one group twice; that group nests Debug twice and itself.
/// Debug, as its own root, is empty. Replies follow the scene name, so the
/// two root lists may be in flight together.
async fn serve_flattened_program(socket: &mut MockSocket) -> Vec<serde_json::Value> {
    answer_version(socket).await;
    let mut requests = Vec::new();
    while let Some(request) = wire::next_request(socket).await {
        let kind = request["d"]["requestType"].as_str().unwrap();
        let name = wire::request_data(&request)["sceneName"].as_str().unwrap();
        let items = match (kind, name) {
            ("GetSceneItemList", "Program") => json!({"sceneItems":[
                scene_container(1, "Group", true),
                scene_container(1, "Group", true)
            ]}),
            ("GetGroupSceneItemList", "Group") => json!({"sceneItems":[
                scene_container(2, "Debug", false),
                scene_container(2, "Debug", false),
                scene_container(3, "Group", true)
            ]}),
            ("GetSceneItemList", "Debug") => json!({"sceneItems":[]}),
            _ => panic!("unexpected {kind} for {name}"),
        };
        wire::send_json(socket, &wire::response(&request, &Reply::Ok(items))).await;
        requests.push(request);
    }
    requests
}

fn scene_container(id: i64, name: &str, group: bool) -> serde_json::Value {
    json!({
        "sceneItemId": id,
        "sceneItemIndex": 0,
        "sourceName": name,
        "sourceType": "OBS_SOURCE_TYPE_SCENE",
        "isGroup": group,
    })
}

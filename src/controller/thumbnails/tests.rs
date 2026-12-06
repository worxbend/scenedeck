use super::*;
use crate::domain::test_support::revision::generation;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::sync::mpsc;
use std::time::Duration;
use tokio::{sync::oneshot, time::timeout};
use tokio_websockets::Message;

struct MockObs {
    client: ObsClient,
    server: JoinHandle<Vec<String>>,
    capture_started: oneshot::Receiver<()>,
    release_capture: oneshot::Sender<()>,
    finish: oneshot::Sender<()>,
}

async fn mock_obs(before: &str, after: &str, hold_video: bool) -> MockObs {
    let (listener, port) = crate::obs::testing::wire::listen().await;
    let before = before.to_owned();
    let after = after.to_owned();
    let (started, capture_started) = oneshot::channel();
    let (release_capture, release) = oneshot::channel();
    let (finish, mut finished) = oneshot::channel();
    let server = tokio::spawn(async move {
        let mut socket = crate::obs::testing::wire::accept(listener).await;
        let mut requests = Vec::new();
        let mut capture_started = Some(started);
        let mut release = release;
        let mut released = false;
        let mut held_capture = None;
        let mut captured = false;
        loop {
            let message = tokio::select! {
                _ = &mut finished => break,
                _ = &mut release, if !released && held_capture.is_some() => {
                    captured = true;
                    released = true;
                    socket.send(Message::text(held_capture.take().unwrap())).await.unwrap();
                    continue;
                }
                message = socket.next() => message.unwrap().unwrap(),
            };
            let request: Value = serde_json::from_str(message.as_text().unwrap()).unwrap();
            let name = request["d"]["requestType"].as_str().unwrap();
            requests.push(name.to_owned());
            let mut hold = false;
            let data = match name {
                "GetVersion" => crate::obs::testing::wire::version(&["png"]),
                "GetVideoSettings" => {
                    if hold_video {
                        if let Some(started) = capture_started.take() {
                            started.send(()).unwrap();
                            hold = true;
                        }
                    }
                    json!({"fpsNumerator":30,"fpsDenominator":1,"baseWidth":1920,"baseHeight":1080,"outputWidth":1920,"outputHeight":1080})
                }
                "GetSceneCollectionList" => {
                    let collection = if captured { &after } else { &before };
                    json!({"currentSceneCollectionName":collection,"sceneCollections":[collection]})
                }
                "GetSourceScreenshot" => {
                    assert_eq!(request["d"]["requestData"]["imageWidth"], 384);
                    assert_eq!(request["d"]["requestData"]["imageHeight"], 216);
                    if let Some(started) = capture_started.take() {
                        started.send(()).unwrap();
                        hold = true;
                    } else {
                        captured = true;
                    }
                    json!({"imageData": crate::obs::client::png_data_uri(1, 1).0})
                }
                other => panic!("unexpected thumbnail request: {other}"),
            };
            let response = json!({"op":7,"d":{"requestId":request["d"]["requestId"],"requestType":name,"requestStatus":{"result":true,"code":100},"responseData":data}}).to_string();
            if hold {
                held_capture = Some(response);
            } else {
                socket.send(Message::text(response)).await.unwrap();
            }
        }
        requests
    });
    let (client, _events) = crate::obs::testing::connect_loopback(port).await.unwrap();
    MockObs {
        client,
        server,
        capture_started,
        release_capture,
        finish,
    }
}

fn controller(client: &ObsClient) -> (ThumbnailController, mpsc::Receiver<AppEvent>) {
    let (tx, rx) = mpsc::sync_channel(8);
    (
        ThumbnailController::new(
            Handle::current(),
            tx,
            Arc::new(Mutex::new(Some(client.clone()))),
        ),
        rx,
    )
}

fn request(client: &ObsClient) -> ThumbnailRequest {
    ThumbnailRequest {
        epoch: generation(7),
        generation: generation(3),
        scope: ProductionScope {
            endpoint: client.endpoint().into(),
            collection: "Expected".into(),
        },
        scene: "Program".into(),
    }
}

fn result(events: &mpsc::Receiver<AppEvent>) -> (ThumbnailRequest, Result<Vec<u8>, String>) {
    match events.try_recv().unwrap() {
        AppEvent::ThumbnailLoaded { request, result } => (request, result),
        event => panic!("unexpected event: {event:?}"),
    }
}

#[tokio::test]
async fn a_new_connection_can_capture_while_a_retired_connection_has_no_image_reply() {
    let old = mock_obs("Expected", "Expected", false).await;
    let current = mock_obs("Expected", "Expected", false).await;
    assert!(old.client.same_connection(&old.client.clone()));
    assert!(!old.client.same_connection(&current.client));
    let (mut controller, events) = controller(&old.client);
    controller.request(request(&old.client));
    old.capture_started.await.unwrap();
    controller.cancel();
    *controller.slot.lock().unwrap() = Some(current.client.clone());
    controller.request(request(&current.client));
    timeout(Duration::from_secs(1), current.capture_started)
        .await
        .unwrap()
        .unwrap();
    current.release_capture.send(()).unwrap();
    timeout(Duration::from_secs(3), controller.task.take().unwrap())
        .await
        .unwrap()
        .unwrap();
    let (request, image) = result(&events);
    assert_eq!(request.scope.endpoint, current.client.endpoint());
    assert_eq!(image.unwrap(), crate::obs::client::png_data_uri(1, 1).1);
    old.finish.send(()).unwrap();
    let old_requests = old.server.await.unwrap();
    assert_eq!(
        old_requests
            .iter()
            .filter(|name| name.as_str() == "GetSourceScreenshot")
            .count(),
        1
    );
    current.finish.send(()).unwrap();
    current.server.await.unwrap();
    assert!(events.try_recv().is_err());
}

#[tokio::test]
async fn cancelling_before_worker_runs_does_not_begin_scope_or_capture_reads() {
    let mock = mock_obs("Expected", "Expected", false).await;
    let (mut controller, events) = controller(&mock.client);
    controller.request(request(&mock.client));
    controller.cancel();
    timeout(Duration::from_secs(3), controller.task.take().unwrap())
        .await
        .unwrap()
        .unwrap();
    assert!(events.try_recv().is_err());
    mock.finish.send(()).unwrap();
    assert_eq!(mock.server.await.unwrap(), ["GetVersion"]);
}

#[tokio::test]
async fn cancelling_during_canvas_read_does_not_start_an_image_capture() {
    let mock = mock_obs("Expected", "Expected", true).await;
    let (mut controller, events) = controller(&mock.client);
    controller.request(request(&mock.client));
    mock.capture_started.await.unwrap(); // The fixture holds GetVideoSettings here.
    controller.cancel();
    mock.release_capture.send(()).unwrap();
    timeout(Duration::from_secs(3), controller.task.take().unwrap())
        .await
        .unwrap()
        .unwrap();
    assert!(events.try_recv().is_err());
    mock.finish.send(()).unwrap();
    assert_eq!(
        mock.server.await.unwrap(),
        ["GetVersion", "GetSceneCollectionList", "GetVideoSettings"]
    );
}

#[tokio::test]
async fn thumbnail_rejects_a_new_endpoint_before_requesting_pixels() {
    let mock = mock_obs("Expected", "Expected", false).await;
    let (mut controller, events) = controller(&mock.client);
    let mut request = request(&mock.client);
    request.scope.endpoint = "other:4455".into();
    controller.request(request);
    timeout(Duration::from_secs(3), controller.task.take().unwrap())
        .await
        .unwrap()
        .unwrap();
    assert!(result(&events).1.unwrap_err().contains("endpoint changed"));
    mock.finish.send(()).unwrap();
    assert_eq!(mock.server.await.unwrap(), ["GetVersion"]);
}

#[tokio::test]
async fn a_completion_that_finds_the_gtk_queue_full_is_counted_as_dropped() {
    let mock = mock_obs("Expected", "Expected", false).await;
    let (tx, events) = mpsc::sync_channel(1);
    tx.send(AppEvent::GraphInvalidated).unwrap();
    let slot = Arc::new(Mutex::new(Some(mock.client.clone())));
    let mut controller = ThumbnailController::new(Handle::current(), tx, slot);
    let mut request = request(&mock.client);
    request.scope.endpoint = "other:4455".into();
    controller.request(request);
    timeout(Duration::from_secs(3), controller.task.take().unwrap())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(controller.publisher.dropped.load(Ordering::Relaxed), 1);
    assert!(matches!(events.try_recv(), Ok(AppEvent::GraphInvalidated)));
    assert!(events.try_recv().is_err());
    mock.finish.send(()).unwrap();
    assert_eq!(mock.server.await.unwrap(), ["GetVersion"]);
}

#[tokio::test]
async fn thumbnail_rejects_a_changed_collection_before_requesting_pixels() {
    let mock = mock_obs("Other", "Other", false).await;
    let (mut controller, events) = controller(&mock.client);
    controller.request(request(&mock.client));
    timeout(Duration::from_secs(3), controller.task.take().unwrap())
        .await
        .unwrap()
        .unwrap();
    assert!(result(&events)
        .1
        .unwrap_err()
        .contains("collection changed"));
    mock.finish.send(()).unwrap();
    assert_eq!(
        mock.server.await.unwrap(),
        ["GetVersion", "GetSceneCollectionList"]
    );
}

#[tokio::test]
async fn late_image_is_discarded_when_collection_changes_during_capture() {
    let mock = mock_obs("Expected", "Other", false).await;
    let (mut controller, events) = controller(&mock.client);
    controller.request(request(&mock.client));
    mock.capture_started.await.unwrap();
    mock.release_capture.send(()).unwrap();
    timeout(Duration::from_secs(3), controller.task.take().unwrap())
        .await
        .unwrap()
        .unwrap();
    let (request, image) = result(&events);
    assert_eq!(
        (request.epoch, request.generation),
        (generation(7), generation(3))
    );
    assert!(image.unwrap_err().contains("collection changed"));
    mock.finish.send(()).unwrap();
    assert_eq!(mock.server.await.unwrap().len(), 5);
}

#[tokio::test]
async fn cancelled_capture_publishes_no_late_image() {
    let mock = mock_obs("Expected", "Expected", false).await;
    let (mut controller, events) = controller(&mock.client);
    controller.request(request(&mock.client));
    mock.capture_started.await.unwrap();
    controller.cancel();
    mock.release_capture.send(()).unwrap();
    timeout(Duration::from_secs(3), controller.task.take().unwrap())
        .await
        .unwrap()
        .unwrap();
    timeout(Duration::from_secs(3), mock.client.get_version())
        .await
        .unwrap()
        .unwrap();
    assert!(events.try_recv().is_err());
    mock.finish.send(()).unwrap();
    assert_eq!(
        mock.server
            .await
            .unwrap()
            .iter()
            .filter(|name| name.as_str() == "GetSceneCollectionList")
            .count(),
        1
    );
}

#[tokio::test]
async fn a_stalled_capture_times_out_without_waiting_for_the_image() {
    let mock = mock_obs("Expected", "Expected", false).await;
    let (mut controller, events) = controller(&mock.client);
    controller.request(request(&mock.client));
    mock.capture_started.await.unwrap();
    let timeout_event = timeout(Duration::from_secs(3), async {
        loop {
            if let Ok(event) = events.try_recv() {
                break event;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
    assert!(
        matches!(timeout_event, AppEvent::ThumbnailLoaded {result: Err(error), ..} if error.contains("timed out"))
    );
    assert!(!controller.task.as_ref().unwrap().is_finished());
    // Repeated timeouts/page hides cannot enqueue new protocol transactions.
    for token in 4..68 {
        controller.cancel();
        let mut retry = request(&mock.client);
        retry.generation = generation(token);
        controller.request(retry);
        assert!(result(&events)
            .1
            .unwrap_err()
            .contains("still awaiting OBS"));
    }
    // The image remains unanswered beyond the ordinary request deadline.
    // Optional work must neither retire controls nor reopen image admission.
    tokio::time::sleep(Duration::from_secs(9)).await;
    assert!(!controller.task.as_ref().unwrap().is_finished());
    controller.request(request(&mock.client));
    assert!(result(&events)
        .1
        .unwrap_err()
        .contains("still awaiting OBS"));
    // An independent control read can finish while the image reply is held.
    timeout(Duration::from_secs(3), mock.client.get_version())
        .await
        .unwrap()
        .unwrap();
    mock.release_capture.send(()).unwrap();
    timeout(Duration::from_secs(3), controller.task.take().unwrap())
        .await
        .unwrap()
        .unwrap();
    assert!(events.try_recv().is_err());
    controller.request(request(&mock.client));
    timeout(Duration::from_secs(3), controller.task.take().unwrap())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        result(&events).1.unwrap(),
        crate::obs::client::png_data_uri(1, 1).1
    );
    mock.finish.send(()).unwrap();
    let requests = mock.server.await.unwrap();
    assert_eq!(
        requests
            .iter()
            .filter(|name| name.as_str() == "GetSourceScreenshot")
            .count(),
        2,
        "one stalled request and one request after draining; retries cannot add protocol IDs"
    );
    assert_eq!(
        requests
            .iter()
            .filter(|name| name.as_str() == "GetSceneCollectionList")
            .count(),
        3,
        "cancelled/timed-out captures do not start a follow-up collection read"
    );
}

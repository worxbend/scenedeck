use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use futures_util::SinkExt;
use serde_json::json;
use tokio_websockets::{CloseCode, Message};

use super::super::bounded::collect_bounded_ordered;
use crate::domain::kernel::identity::{ObsUuid, SceneRef};
use crate::infra::error::AppError;
use crate::obs::event::{ObsEvent, StreamStep};
use crate::obs::testing::scripted::{mock_client, unresponsive_client, ScriptedObs};
use crate::obs::testing::wire::{self, Reply};
use crate::obs::testing::{self, connect_loopback};

/// Hello, then close the socket with an OBS close code once Identify arrives.
async fn close_handshake(listener: tokio::net::TcpListener, code: u16, reason: &str) {
    let (tcp, _) = listener.accept().await.unwrap();
    let (_, mut socket) = tokio_websockets::ServerBuilder::new()
        .accept(tcp)
        .await
        .unwrap();
    wire::send_json(
        &mut socket,
        &json!({"op":0,"d":{"obsWebSocketVersion":"5.5.0","rpcVersion":1}}),
    )
    .await;
    let _identify = wire::read_json(&mut socket).await;
    socket
        .send(Message::close(
            Some(CloseCode::try_from(code).unwrap()),
            reason,
        ))
        .await
        .unwrap();
}

#[tokio::test]
async fn a_rejected_password_is_an_authentication_failure() {
    let (listener, port) = wire::listen().await;
    let server = tokio::spawn(close_handshake(listener, 4009, "Authentication failed."));

    let Err(error) = connect_loopback(port).await else {
        panic!("authentication close connected");
    };

    assert!(
        matches!(&error, AppError::Auth(detail) if detail == "Authentication failed."),
        "{error}"
    );
    server.await.unwrap();
}

#[tokio::test]
async fn any_other_handshake_close_stays_a_connection_failure() {
    let (listener, port) = wire::listen().await;
    let server = tokio::spawn(close_handshake(listener, 4000, "Unknown"));

    let Err(error) = connect_loopback(port).await else {
        panic!("handshake close connected");
    };

    assert!(matches!(error, AppError::Connection(_)), "{error}");
    server.await.unwrap();
}

#[tokio::test]
async fn connect_negotiates_obs_websocket_and_requests_meter_events() {
    let (listener, port) = wire::listen().await;
    let (send_event, event_requested) = tokio::sync::oneshot::channel();
    let (release_server, hold_server) = tokio::sync::oneshot::channel();

    let server = tokio::spawn(async move {
        let (mut websocket, identify) = wire::accept_with_identify(listener).await;

        let version_request = wire::read_json(&mut websocket).await;
        assert_eq!(version_request["op"], 6);
        assert_eq!(version_request["d"]["requestType"], "GetVersion");
        let version = Reply::Ok(wire::version(&[]));
        wire::send_json(&mut websocket, &wire::response(&version_request, &version)).await;

        event_requested.await.expect("request mock OBS event");
        let scene_changed = wire::event(
            "CurrentProgramSceneChanged",
            obws::requests::EventSubscription::SCENES.bits(),
            json!({
                "sceneName": "Program",
                "sceneUuid": "00000000-0000-0000-0000-000000000001"
            }),
        );
        wire::send_json(&mut websocket, &scene_changed).await;

        let _ = hold_server.await;
        identify
    });

    let (client, mut events) = tokio::time::timeout(Duration::from_secs(2), connect_loopback(port))
        .await
        .expect("OBS handshake timed out")
        .expect("OBS handshake failed");

    send_event.send(()).expect("request mock OBS event");
    assert_eq!(
        tokio::time::timeout(
            Duration::from_secs(2),
            events.next(&client, Duration::from_secs(2))
        )
        .await
        .expect("OBS event timed out"),
        StreamStep::Event(ObsEvent::CurrentProgramSceneChanged(SceneRef {
            name: "Program".into(),
            uuid: ObsUuid::parse("00000000-0000-0000-0000-000000000001"),
        }))
    );

    release_server.send(()).expect("release mock OBS server");
    let identify = server.await.expect("mock OBS task panicked");
    assert_eq!(identify["op"], 1);
    assert_eq!(identify["d"]["rpcVersion"], 1);
    let subscriptions = identify["d"]["eventSubscriptions"]
        .as_u64()
        .expect("Identify includes numeric event subscriptions");
    assert_ne!(
        subscriptions & u64::from(obws::requests::EventSubscription::INPUT_VOLUME_METERS.bits()),
        0,
        "volume-meter events must be requested during the handshake"
    );

    drop(events);
    drop(client);
}

#[tokio::test]
async fn bounded_collection_preserves_input_order_and_limit() {
    let active = Arc::new(AtomicUsize::new(0));
    let maximum = Arc::new(AtomicUsize::new(0));

    let values = collect_bounded_ordered(0..6, 2, |value| {
        let active = Arc::clone(&active);
        let maximum = Arc::clone(&maximum);
        async move {
            let now_active = active.fetch_add(1, Ordering::SeqCst) + 1;
            maximum.fetch_max(now_active, Ordering::SeqCst);
            tokio::time::sleep(Duration::from_millis((6 - value) * 2)).await;
            active.fetch_sub(1, Ordering::SeqCst);
            Ok::<_, ()>(value)
        }
    })
    .await
    .unwrap();

    assert_eq!(values, vec![0, 1, 2, 3, 4, 5]);
    assert_eq!(maximum.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn bounded_collection_reports_the_first_error_in_input_order() {
    let error = collect_bounded_ordered(0..4, 4, |value| async move {
        tokio::time::sleep(Duration::from_millis(if value == 1 { 10 } else { 1 })).await;
        match value {
            1 => Err("first"),
            2 => Err("second"),
            _ => Ok(value),
        }
    })
    .await
    .unwrap_err();

    assert_eq!(error, "first");
}

#[tokio::test]
async fn version_names_the_connection_and_endpoint_the_client_was_opened_for() {
    let (client, server) = mock_client(vec![("GetVersion", wire::version(&["png"]))]).await;

    let info = client.get_version().await.unwrap();

    assert_eq!(info.connection_id, testing::loopback_connection());
    assert_eq!(info.endpoint, client.endpoint());
    assert!(info.endpoint.starts_with("127.0.0.1:"), "{}", info.endpoint);
    assert_eq!(server.finish().await.len(), 2);
}

#[tokio::test]
async fn configured_fps_is_observed_separately_from_measured_jitter() {
    for (numerator, denominator, expected) in [
        (30, 1, Some(30.0)),
        (60000, 1001, Some(60000.0 / 1001.0)),
        (60, 1, Some(60.0)),
        (120, 1, Some(120.0)),
        (144, 1, Some(144.0)),
        (0, 1, None),
        (60, 0, None),
    ] {
        let (client, server) = ScriptedObs::by_type([
            ("GetStats", Reply::Ok(stats_body())),
            ("GetStreamStatus", Reply::Ok(stream_body())),
            (
                "GetVideoSettings",
                Reply::Ok(video_body(numerator, denominator)),
            ),
        ])
        .connect()
        .await;
        let (stats, health) = client.get_session_stats().await;
        let stats = stats.unwrap();
        assert_eq!(stats.configured_fps, expected);
        assert_eq!(stats.active_fps, 60.01);
        assert!(health.is_ok());
        // Connect, the two joined reads, and one video-settings read.
        assert_eq!(server.finish().await.len(), 4);
    }
}

fn stats_body() -> serde_json::Value {
    json!({
        "cpuUsage": 1.0,
        "memoryUsage": 2.0,
        "availableDiskSpace": 3.0,
        "activeFps": 60.01,
        "averageFrameRenderTime": 1.0,
        "renderSkippedFrames": 0,
        "renderTotalFrames": 100,
        "outputSkippedFrames": 0,
        "outputTotalFrames": 100,
        "webSocketSessionIncomingMessages": 0,
        "webSocketSessionOutgoingMessages": 0,
    })
}

fn stream_body() -> serde_json::Value {
    json!({
        "outputActive": true,
        "outputReconnecting": false,
        "outputTimecode": "00:00:01.000",
        "outputDuration": 1000,
        "outputCongestion": 0.0,
        "outputBytes": 125_000,
        "outputSkippedFrames": 0,
        "outputTotalFrames": 60,
    })
}

fn video_body(numerator: u32, denominator: u32) -> serde_json::Value {
    json!({
        "fpsNumerator": numerator,
        "fpsDenominator": denominator,
        "baseWidth": 1920,
        "baseHeight": 1080,
        "outputWidth": 1920,
        "outputHeight": 1080,
    })
}

fn stats_replies(video: Reply) -> Vec<(&'static str, Reply)> {
    vec![
        ("GetStats", Reply::Ok(stats_body())),
        ("GetStreamStatus", Reply::Ok(stream_body())),
        ("GetVideoSettings", video),
    ]
}

fn video_reads(counts: &crate::obs::testing::scripted::RequestCounts) -> usize {
    counts
        .snapshot()
        .get("GetVideoSettings")
        .copied()
        .unwrap_or(0)
}

#[tokio::test(start_paused = true)]
async fn video_settings_are_read_once_per_ttl_window() {
    let obs = ScriptedObs::by_type(stats_replies(Reply::Ok(video_body(60, 1))));
    let counts = obs.counts();
    let (client, server) = obs.connect().await;

    for _ in 0..3 {
        let (stats, health) = client.get_session_stats().await;
        assert_eq!(stats.unwrap().configured_fps, Some(60.0));
        assert!(health.unwrap().active);
    }
    assert_eq!(video_reads(&counts), 1);
    assert_eq!(counts.snapshot()["GetStats"], 3);
    assert_eq!(counts.snapshot()["GetStreamStatus"], 3);

    tokio::time::advance(super::stats::VIDEO_SETTINGS_TTL - Duration::from_secs(1)).await;
    let (stats, _) = client.get_session_stats().await;
    assert_eq!(stats.unwrap().configured_fps, Some(60.0));
    assert_eq!(video_reads(&counts), 1);

    tokio::time::advance(Duration::from_secs(1)).await;
    let (stats, _) = client.get_session_stats().await;
    assert_eq!(stats.unwrap().configured_fps, Some(60.0));
    assert_eq!(video_reads(&counts), 2);
    server.finish().await;
}

#[tokio::test(start_paused = true)]
async fn a_profile_change_during_the_video_settings_read_drops_that_ratio() {
    let obs = ScriptedObs::by_type(stats_replies(Reply::Ok(video_body(60, 1))))
        .delaying_replies(Duration::from_millis(50));
    let counts = obs.counts();
    let (client, server) = obs.connect().await;
    let polling = client.clone();
    let poll = tokio::spawn(async move { polling.get_session_stats().await });
    loop {
        if video_reads(&counts) >= 1 {
            break;
        }
        tokio::task::yield_now().await;
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    client.invalidate_video_settings();
    let Ok((stats, _)) = poll.await else {
        panic!("stats poll did not finish");
    };
    let Ok(stats) = stats else {
        panic!("stats counters failed");
    };
    assert_eq!(stats.configured_fps, None);
    let (stats, _) = client.get_session_stats().await;
    let Ok(stats) = stats else {
        panic!("the next poll must read the new profile");
    };
    assert_eq!(stats.configured_fps, Some(60.0));
    assert!(video_reads(&counts) >= 2);
    server.finish().await;
}

#[tokio::test]
async fn a_missed_video_settings_read_is_not_cached() {
    let obs = ScriptedObs::by_type(stats_replies(Reply::err(207)));
    let counts = obs.counts();
    let (client, server) = obs.connect().await;

    for _ in 0..2 {
        let (stats, health) = client.get_session_stats().await;
        assert_eq!(stats.unwrap().configured_fps, None);
        assert!(health.is_ok());
    }
    assert_eq!(video_reads(&counts), 2);
    server.finish().await;
}

#[tokio::test]
async fn profile_and_collection_changes_reread_video_settings() {
    let obs = ScriptedObs::by_type(stats_replies(Reply::Ok(video_body(60, 1))));
    let counts = obs.counts();
    let session = obs.connect_with_events().await;
    let mut events = session.events;
    let client = session.client;
    let server = session.server;

    let (stats, _) = client.get_session_stats().await;
    assert_eq!(stats.unwrap().configured_fps, Some(60.0));
    assert_eq!(video_reads(&counts), 1);

    for (event_type, data) in [
        ("CurrentProfileChanged", json!({"profileName": "Alt"})),
        (
            "CurrentSceneCollectionChanged",
            json!({"sceneCollectionName": "Next"}),
        ),
    ] {
        server.push(wire::event(
            event_type,
            obws::requests::EventSubscription::CONFIG.bits(),
            data,
        ));
        let step = tokio::time::timeout(
            Duration::from_secs(2),
            events.next(&client, Duration::from_secs(2)),
        )
        .await
        .expect("video-settings invalidation event timed out");
        assert!(matches!(step, StreamStep::Event(_)), "{step:?}");
        let _ = client.get_session_stats().await;
    }
    assert_eq!(video_reads(&counts), 3);
    server.finish().await;
}

#[tokio::test]
async fn session_stats_sends_stats_and_stream_before_either_replies() {
    let (client, mut seen, server) = unresponsive_client().await;
    let read = tokio::spawn(async move {
        let _ = client.get_session_stats().await;
    });

    let mut names = Vec::new();
    let saw_both = tokio::time::timeout(Duration::from_secs(2), async {
        while names.len() < 2 {
            let request = seen.recv().await.expect("mock closed before both reads");
            if let Some(name) = request["d"]["requestType"].as_str() {
                names.push(name.to_owned());
            }
        }
    })
    .await;
    assert!(saw_both.is_ok(), "in flight before any reply: {names:?}");
    names.sort();
    assert_eq!(names, ["GetStats", "GetStreamStatus"]);

    read.abort();
    let _ = read.await;
    let _ = tokio::time::timeout(Duration::from_secs(2), server).await;
}

#[tokio::test]
async fn disconnect_returns_shutdown_while_an_image_request_is_unanswered() {
    let (client, mut seen, server) = unresponsive_client().await;
    let image = {
        let client = client.clone();
        tokio::spawn(async move { client.get_thumbnail_collection().await })
    };
    let frame = tokio::time::timeout(Duration::from_secs(2), seen.recv())
        .await
        .expect("image request")
        .expect("socket");
    assert_eq!(frame["d"]["requestType"], "GetSceneCollectionList");
    client.begin_disconnect();
    let shutdown = tokio::time::timeout(Duration::from_millis(200), client.disconnect_client())
        .await
        .expect("shutdown handle must not wait out the unanswered image request")
        .expect("disconnect");
    let stop = tokio::spawn(async move { shutdown.set_streaming_if(false, &|| true).await });
    let frame = tokio::time::timeout(Duration::from_secs(2), seen.recv())
        .await
        .expect("StopStream")
        .expect("socket");
    assert_eq!(frame["d"]["requestType"], "StopStream");
    stop.abort();
    let _ = stop.await;
    image.abort();
    drop(client);
    let _ = tokio::time::timeout(Duration::from_secs(2), server).await;
}

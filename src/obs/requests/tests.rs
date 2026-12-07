use super::MAX_CONCURRENT_REQUESTS;
use crate::domain::audio::gain::VolumeDb;
use crate::domain::{audio::command::AudioCommand, control::ControlAction};
use crate::infra::error::AppError;
use crate::obs::client::ObsClient;
use crate::obs::testing::client_ext::ObsClientTestExt;
use crate::obs::testing::connect_loopback;
use crate::obs::testing::scripted::{mock_client, unresponsive_client, ScriptedObs};
use crate::obs::testing::stateful::{Request, StatefulObs, When};
use crate::obs::testing::wire::{self, Reply};
use serde_json::json;
use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};

#[tokio::test]
async fn cancelled_requests_retire_admission_and_bound_unanswered_wire_work() {
    let (client, mut seen, server) = unresponsive_client().await;
    let mut tasks = Vec::new();
    for _ in 0..32 {
        let client = client.clone();
        tasks.push(tokio::spawn(async move { client.get_version().await }));
    }
    for _ in 0..MAX_CONCURRENT_REQUESTS {
        tokio::time::timeout(std::time::Duration::from_secs(2), seen.recv())
            .await
            .unwrap()
            .unwrap();
    }
    for task in &tasks {
        task.abort();
    }
    for task in tasks {
        let _ = task.await;
    }
    tokio::time::timeout(std::time::Duration::from_secs(2), client.wait_retired())
        .await
        .unwrap();
    for _ in 0..64 {
        assert!(client.get_version().await.is_err());
    }
    drop(client);
    let requests = tokio::time::timeout(std::time::Duration::from_secs(2), server)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(requests.len(), MAX_CONCURRENT_REQUESTS);
}

#[tokio::test]
async fn retiring_connection_prevents_queued_mutation_from_reaching_wire() {
    let (client, mut seen, server) = unresponsive_client().await;
    let mut tasks = Vec::new();
    for _ in 0..MAX_CONCURRENT_REQUESTS {
        let client = client.clone();
        tasks.push(tokio::spawn(async move { client.get_version().await }));
    }
    for _ in 0..MAX_CONCURRENT_REQUESTS {
        tokio::time::timeout(std::time::Duration::from_secs(2), seen.recv())
            .await
            .unwrap()
            .unwrap();
    }
    let command = {
        let client = client.clone();
        tokio::spawn(async move { client.set_current_program_scene("Must not send").await })
    };
    let retirement = {
        let client = client.clone();
        tokio::spawn(async move { client.wait_retired().await })
    };
    client.retire();
    retirement.await.unwrap();
    assert!(command.await.unwrap().is_err());
    for task in tasks {
        assert!(task.await.unwrap().is_err());
    }
    drop(client);
    let requests = tokio::time::timeout(std::time::Duration::from_secs(2), server)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(requests.len(), MAX_CONCURRENT_REQUESTS);
    assert!(requests
        .iter()
        .all(|r| r["d"]["requestType"] == "GetVersion"));
}

#[tokio::test]
async fn response_deadline_retires_admission_instead_of_accumulating_registrations() {
    let (client, _seen, server) = unresponsive_client().await;
    let error = tokio::time::timeout(std::time::Duration::from_secs(12), client.get_version())
        .await
        .unwrap()
        .unwrap_err();
    assert!(error.to_string().contains("request deadline"), "{error}");
    for _ in 0..16 {
        assert!(client.get_version().await.is_err());
    }
    drop(client);
    assert_eq!(
        tokio::time::timeout(std::time::Duration::from_secs(2), server)
            .await
            .unwrap()
            .unwrap()
            .len(),
        1
    );
}

#[tokio::test]
async fn cancelled_optional_image_lane_is_bounded_without_retiring_controls() {
    let (client, mut seen, server) = unresponsive_client().await;
    let image = {
        let client = client.clone();
        tokio::spawn(async move { client.get_thumbnail_collection().await })
    };
    let frame = tokio::time::timeout(std::time::Duration::from_secs(2), seen.recv())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(frame["d"]["requestType"], "GetSceneCollectionList");
    image.abort();
    assert!(image.await.unwrap_err().is_cancelled());
    for _ in 0..64 {
        assert!(client.get_thumbnail_collection().await.is_err());
    }
    assert!(client.retirement_reason().is_none());
    // Control admission still reaches the actual socket, not a fake gate.
    let control = {
        let client = client.clone();
        tokio::spawn(async move { client.get_version().await })
    };
    let frame = tokio::time::timeout(std::time::Duration::from_secs(2), seen.recv())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(frame["d"]["requestType"], "GetVersion");
    client.retire();
    assert!(control.await.unwrap().is_err());
    drop(client);
    let frames = tokio::time::timeout(std::time::Duration::from_secs(2), server)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(frames.len(), 2);
}

#[tokio::test]
async fn graceful_shutdown_handle_is_issued_once_and_never_reopens_controls() {
    let (client, server) = mock_client(vec![("GetRecordStatus", json!({"outputActive":false,"outputPaused":false,"outputTimecode":"00:00:00.000","outputDuration":0,"outputBytes":0}))]).await;
    client.begin_disconnect();
    let shutdown = client.disconnect_client().await.unwrap();
    assert!(client.same_connection(&shutdown));
    assert!(client.disconnect_client().await.is_err());
    shutdown.get_record_status().await.unwrap();
    // Retirement releases parked ordinary callers without polling a mutation.
    client.retire();
    assert!(client
        .set_current_program_scene("Must not send")
        .await
        .is_err());
    assert_eq!(server.finish().await.len(), 2);
}

#[tokio::test]
async fn ordinary_server_rejection_keeps_connection_admission_usable() {
    let (client, server) = ScriptedObs::ordered(vec![
        ("SetCurrentProgramScene", Reply::err(600)),
        ("SetCurrentProgramScene", Reply::Ok(json!({}))),
    ])
    .connect()
    .await;
    assert!(client.set_current_program_scene("Missing").await.is_err());
    client.set_current_program_scene("Program").await.unwrap();
    assert_eq!(server.finish().await.len(), 3);
}

#[tokio::test]
async fn cancellation_while_waiting_for_connection_admission_does_not_poll_a_mutation() {
    let mut mock = StatefulObs::default()
        .hold(Request::GetVersion, When::AfterFirst)
        .connect()
        .await;
    let mut reads = Vec::new();
    for _ in 0..8 {
        let client = mock.client.clone();
        reads.push(tokio::spawn(async move { client.get_version().await }));
    }
    mock.wait(Request::GetVersion, 9).await;
    let valid = Arc::new(AtomicBool::new(true));
    let lease = valid.clone();
    let client = mock.client.clone();
    let (polled, queued) = oneshot::channel();
    let mutation = tokio::spawn(async move {
        let action = ControlAction::Audio(AudioCommand::Mute {
            input: "MicA".into(),
            muted: true,
        });
        let check = || lease.load(Ordering::Acquire);
        let write = client.execute_control_if(&action, &check);
        tokio::pin!(write);
        let mut polled = Some(polled);
        std::future::poll_fn(|context| {
            if let Some(polled) = polled.take() {
                let _ = polled.send(());
            }
            write.as_mut().poll(context)
        })
        .await
    });
    queued.await.unwrap();
    valid.store(false, Ordering::Release);
    mock.release_all().await;
    for read in reads {
        read.await.unwrap().unwrap();
    }
    assert!(mutation.await.unwrap().is_err());
    assert!(
        mock.client.retirement_reason().is_none(),
        "a skipped, unpolled request does not poison admission"
    );
    let frames = mock.stop().await;
    assert_eq!(frames.count(Request::GetVersion), 9);
    assert_eq!(frames.count(Request::SetInputMute), 0);
}

fn gate_with_deadline(deadline: std::time::Duration) -> super::RequestGate {
    super::RequestGate::new(1, Some(deadline))
}

#[tokio::test]
async fn failed_validity_check_reports_a_stale_request_not_a_disconnect() {
    let gate = super::RequestGate::default();
    let polled = AtomicBool::new(false);
    let request = async {
        polled.store(true, Ordering::Release);
        Ok(())
    };

    let error = gate.run_if_valid(request, &|| false).await.unwrap_err();

    assert!(matches!(error, super::GateError::Stale), "{error}");
    assert!(
        !polled.load(Ordering::Acquire),
        "a stale request is never polled"
    );
    assert!(gate.retirement_reason().is_none());
}

#[tokio::test]
async fn request_deadline_reports_a_gate_timeout_and_retires_admission() {
    let gate = gate_with_deadline(std::time::Duration::from_millis(20));

    let error = gate
        .run(std::future::pending::<obws::error::Result<()>>())
        .await
        .unwrap_err();

    assert!(matches!(error, super::GateError::Timeout), "{error}");
    assert!(!error
        .to_string()
        .contains("connection could be established"));
    assert!(gate.retirement_reason().is_some());
}

#[tokio::test]
async fn retired_admission_reports_retired_without_polling_the_request() {
    let gate = super::RequestGate::default();
    gate.retire();
    let polled = AtomicBool::new(false);
    let request = async {
        polled.store(true, Ordering::Release);
        Ok(())
    };

    let error = gate.run(request).await.unwrap_err();

    assert!(matches!(error, super::GateError::Retired), "{error}");
    assert!(!polled.load(Ordering::Acquire));
}

#[tokio::test]
async fn an_in_flight_request_reports_a_deadline_retirement_as_timeout() {
    let gate = super::RequestGate::default();
    let pending = gate.run(std::future::pending::<obws::error::Result<()>>());
    tokio::pin!(pending);
    assert!(futures_util::poll!(pending.as_mut()).is_pending());

    gate.retire_with_reason(super::RetirementReason::Deadline);
    assert!(matches!(pending.await, Err(super::GateError::Timeout)));
}

#[tokio::test]
async fn retiring_during_an_admitted_request_reports_retired() {
    let gate = super::RequestGate::default();
    let request = gate.run(std::future::pending::<obws::error::Result<()>>());
    tokio::pin!(request);
    assert!(futures_util::poll!(request.as_mut()).is_pending());

    gate.retire();

    assert!(matches!(request.await, Err(super::GateError::Retired)));
}

#[tokio::test]
async fn upstream_failure_passes_through_unchanged() {
    let gate = super::RequestGate::default();

    let error = gate
        .run(async { Err::<(), _>(obws::error::Error::Disconnected) })
        .await
        .unwrap_err();

    assert!(matches!(
        error,
        super::GateError::Upstream(obws::error::Error::Disconnected)
    ));
    assert!(gate.retirement_reason().is_none());
}

#[test]
fn retirement_watch_carries_the_reason() {
    let gate = super::RequestGate::default();
    let mut seen = gate.retired.subscribe();
    assert!(seen.borrow().is_none());
    assert!(gate.retirement_reason().is_none());

    gate.retire();
    assert_eq!(
        *seen.borrow_and_update(),
        Some(super::RetirementReason::Cancelled)
    );
    assert_eq!(gate.retirement_reason(), *seen.borrow());

    gate.retire_with_reason(super::RetirementReason::Deadline);
    assert_eq!(
        *seen.borrow_and_update(),
        Some(super::RetirementReason::Deadline)
    );
    gate.retire();
    assert_eq!(gate.retirement_reason(), *seen.borrow());
}

#[tokio::test]
async fn profile_and_collection_switches_follow_a_pending_volume_write() {
    let mut obs = HeldObs::connect().await;

    switch_follows_volume(&mut obs, 0, "SetCurrentProfile", |client| async move {
        client.set_current_profile(&"Show".into()).await
    })
    .await;
    switch_follows_volume(
        &mut obs,
        2,
        "SetCurrentSceneCollection",
        |client| async move { client.set_current_scene_collection(&"Main".into()).await },
    )
    .await;

    assert_eq!(
        obs.finish().await,
        [
            "SetInputVolume",
            "SetCurrentProfile",
            "SetInputVolume",
            "SetCurrentSceneCollection",
        ]
    );
}

/// A switch issued while a volume write is unanswered must be the next frame
/// after that write, not a frame that passes it.
async fn switch_follows_volume<F, Fut>(
    obs: &mut HeldObs,
    already: usize,
    request_type: &'static str,
    switch_with: F,
) where
    F: FnOnce(ObsClient) -> Fut,
    Fut: Future<Output = Result<(), AppError>>,
{
    obs.hold().await;
    let client = obs.client.clone();
    let volume = tokio::spawn(async move { client.execute_control(&volume_write()).await });
    assert_eq!(obs.next_seen().await, "SetInputVolume");
    assert_eq!(obs.count().await, already + 1);

    let switch = switch_with(obs.client.clone());
    tokio::pin!(switch);
    let mut parked = false;
    for _ in 0..8 {
        assert!(
            futures_util::poll!(&mut switch).is_pending(),
            "{request_type} finished before the volume write"
        );
        if obs.client.waiting_writes() == 1 {
            parked = true;
            break;
        }
        tokio::task::yield_now().await;
    }
    assert!(
        parked,
        "{request_type} was not held behind the pending volume write"
    );
    assert_eq!(
        obs.count().await,
        already + 1,
        "{request_type} reached OBS while a volume write was still unanswered"
    );

    obs.release().await;
    switch.await.unwrap();
    volume.await.unwrap().unwrap();
    assert_eq!(obs.next_seen().await, request_type);
}

fn volume_write() -> ControlAction {
    ControlAction::Audio(AudioCommand::Volume {
        input: "Mic".into(),
        db: VolumeDb::clamped(0.0),
    })
}

/// Loopback OBS that holds setter replies until the test releases them.
struct HeldObs {
    client: ObsClient,
    seen: mpsc::UnboundedReceiver<String>,
    controls: mpsc::UnboundedSender<HoldControl>,
    server: tokio::task::JoinHandle<Vec<String>>,
}

enum HoldControl {
    Hold(oneshot::Sender<()>),
    Release(oneshot::Sender<()>),
    Count(oneshot::Sender<usize>),
}

impl HeldObs {
    async fn connect() -> Self {
        let (listener, port) = wire::listen().await;
        let (seen_tx, seen) = mpsc::unbounded_channel();
        let (controls_tx, controls) = mpsc::unbounded_channel();
        let server = tokio::spawn(async move {
            let mut socket = wire::accept(listener).await;
            let version = wire::read_json(&mut socket).await;
            wire::send_json(
                &mut socket,
                &wire::response(&version, &Reply::Ok(wire::version(&[]))),
            )
            .await;
            serve_held(socket, seen_tx, controls).await
        });
        let (client, _events) = connect_loopback(port).await.unwrap();
        Self {
            client,
            seen,
            controls: controls_tx,
            server,
        }
    }

    async fn hold(&self) {
        self.ask(HoldControl::Hold).await;
    }

    async fn release(&self) {
        self.ask(HoldControl::Release).await;
    }

    async fn count(&self) -> usize {
        let (done, applied) = oneshot::channel();
        self.controls.send(HoldControl::Count(done)).unwrap();
        applied.await.unwrap()
    }

    async fn next_seen(&mut self) -> String {
        tokio::time::timeout(Duration::from_secs(2), self.seen.recv())
            .await
            .unwrap()
            .unwrap()
    }

    async fn finish(self) -> Vec<String> {
        drop(self.client);
        drop(self.controls);
        tokio::time::timeout(Duration::from_secs(2), self.server)
            .await
            .unwrap()
            .unwrap()
    }

    async fn ask(&self, control: fn(oneshot::Sender<()>) -> HoldControl) {
        let (done, applied) = oneshot::channel();
        self.controls.send(control(done)).unwrap();
        applied.await.unwrap();
    }
}

async fn serve_held(
    mut socket: wire::MockSocket,
    seen: mpsc::UnboundedSender<String>,
    mut controls: mpsc::UnboundedReceiver<HoldControl>,
) -> Vec<String> {
    let mut order = Vec::new();
    let mut held = Vec::new();
    let mut holding = false;
    loop {
        tokio::select! {
            biased;
            request = wire::next_request(&mut socket) => {
                let Some(request) = request else { break };
                let name = request["d"]["requestType"].as_str().unwrap_or("").to_owned();
                order.push(name.clone());
                // The test may stop watching; keep the socket moving.
                let _ = seen.send(name);
                let response = wire::response(&request, &Reply::Ok(json!({})));
                if holding {
                    held.push(response);
                } else {
                    wire::send_json(&mut socket, &response).await;
                }
            }
            control = controls.recv() => {
                let Some(control) = control else { break };
                match control {
                    HoldControl::Hold(done) => {
                        holding = true;
                        tell(done, ());
                    }
                    HoldControl::Release(done) => {
                        holding = false;
                        for response in held.drain(..) {
                            wire::send_json(&mut socket, &response).await;
                        }
                        tell(done, ());
                    }
                    HoldControl::Count(done) => tell(done, order.len()),
                }
            }
        }
    }
    order
}

/// The test may have timed out and dropped the oneshot.
fn tell<T>(done: oneshot::Sender<T>, value: T) {
    let _ = done.send(value);
}

#[test]
fn deadline_reason_wins_regardless_of_order() {
    let cancelled_first = super::RequestGate::default();
    cancelled_first.retire();
    cancelled_first.retire_with_reason(super::RetirementReason::Deadline);
    let deadline_first = super::RequestGate::default();
    deadline_first.retire_with_reason(super::RetirementReason::Deadline);
    deadline_first.retire();

    assert_eq!(
        cancelled_first.retirement_reason(),
        deadline_first.retirement_reason()
    );
    assert_eq!(
        deadline_first.retirement_reason(),
        Some(super::RetirementReason::Deadline)
    );
}

#[tokio::test]
async fn a_ready_request_is_kept_when_retirement_is_also_ready() {
    let gate = super::RequestGate::default();
    let (release, answer) = oneshot::channel();
    let request = gate.run(async move {
        answer.await.expect("answer");
        Ok::<u8, obws::error::Error>(7)
    });
    tokio::pin!(request);
    assert!(futures_util::poll!(request.as_mut()).is_pending());
    assert!(release.send(()).is_ok());
    gate.retire();
    assert_eq!(request.await.expect("request"), 7);
}

#[tokio::test]
async fn shutdown_drain_reports_a_deadline_as_timeout() {
    let gate = super::RequestGate::default();
    gate.close();
    let pending = gate.run(std::future::pending::<obws::error::Result<()>>());
    tokio::pin!(pending);
    assert!(futures_util::poll!(pending.as_mut()).is_pending());
    gate.retire_with_reason(super::RetirementReason::Deadline);
    let error = gate.drain_for_shutdown().await.expect_err("draining");
    assert!(matches!(error, super::GateError::Timeout), "{error}");
}

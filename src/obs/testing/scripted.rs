//! Scripted loopback OBS: answers requests from a script and counts them.
//!
//! A request the script does not expect gets an error reply naming the
//! mismatch, and the test's [`MockServer`] fails with that text.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use serde_json::Value;
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};
use tokio::sync::Notify;
use tokio::task::JoinHandle;

use super::wire::{self, MockSocket, Reply};
use crate::infra::sync::lock_or_recover;
use crate::obs::client::ObsClient;
use crate::obs::event::ObsEventStream;

/// The status a mismatch reply carries (`GenericError`).
const MISMATCH_STATUS: u64 = 205;

/// Requests the mock OBS received, keyed by `requestType`.
#[derive(Clone, Default)]
pub(crate) struct RequestCounts(Arc<Mutex<HashMap<String, usize>>>);

impl RequestCounts {
    pub(crate) fn snapshot(&self) -> HashMap<String, usize> {
        lock_or_recover(&self.0).clone()
    }

    fn record(&self, request_type: &str) {
        *lock_or_recover(&self.0)
            .entry(request_type.to_owned())
            .or_default() += 1;
    }
}

/// The first way the client strayed from the script, shared by the server
/// task and the test's [`MockServer`].
#[derive(Clone, Default)]
struct ScriptMismatch(Arc<Mutex<Option<String>>>);

impl ScriptMismatch {
    /// Keeps only the first mismatch; later ones usually follow from it.
    fn record(&self, mismatch: String) {
        lock_or_recover(&self.0).get_or_insert(mismatch);
    }

    fn is_recorded(&self) -> bool {
        lock_or_recover(&self.0).is_some()
    }

    fn take(&self) -> Option<String> {
        lock_or_recover(&self.0).take()
    }
}

enum Script {
    /// Each request must match the next entry; the server stops after the last.
    Ordered(VecDeque<(&'static str, Reply)>),
    /// Any order and any number of times; serves until the client disconnects.
    ByType(HashMap<&'static str, Reply>),
}

impl Script {
    /// The scripted reply, or the mismatch. A mismatched ordered step stays
    /// next, so a later request can still match it.
    fn next_reply(&mut self, request_type: &str) -> Result<Reply, String> {
        match self {
            Self::Ordered(steps) => match steps.pop_front() {
                Some((expected, reply)) if expected == request_type => Ok(reply),
                Some(step) => {
                    let expected = step.0;
                    steps.push_front(step);
                    Err(format!(
                        "scripted OBS expected {expected}, got {request_type}"
                    ))
                }
                None => Err(format!(
                    "unscripted OBS request {request_type} after the script ended"
                )),
            },
            Self::ByType(responders) => responders
                .get(request_type)
                .cloned()
                .ok_or_else(|| format!("unscripted OBS request {request_type}")),
        }
    }

    fn is_exhausted(&self) -> bool {
        matches!(self, Self::Ordered(steps) if steps.is_empty())
    }

    /// A by-type script has no last step, so [`MockServer::finish`] ends it.
    fn ends_on_finish(&self) -> bool {
        matches!(self, Self::ByType(_))
    }

    /// The ordered steps a disconnecting client never requested.
    fn unrequested(&self) -> Option<String> {
        match self {
            Self::Ordered(steps) if !steps.is_empty() => {
                let left: Vec<_> = steps
                    .iter()
                    .map(|(request_type, _)| *request_type)
                    .collect();
                Some(format!("client disconnected before requesting {left:?}"))
            }
            Self::Ordered(_) | Self::ByType(_) => None,
        }
    }
}

/// The running server of a [`ScriptedObs`]. [`Self::finish`] fails the test
/// on a script mismatch; dropping it unfinished reports only a mismatch the
/// server already saw.
#[must_use = "call `finish` so a script mismatch fails the test"]
pub(crate) struct MockServer {
    task: JoinHandle<Vec<Value>>,
    feed: UnboundedSender<Value>,
    stop: Arc<Notify>,
    mismatch: MismatchGuard,
}

impl MockServer {
    /// Send an OBS event frame (see [`wire::event`]) to the connected
    /// client, in push order, between request replies.
    pub(crate) fn push(&self, frame: Value) {
        self.feed
            .send(frame)
            .expect("scripted OBS stopped before the event was pushed");
    }

    /// Wait until the server stops and return every request frame it
    /// answered. An ordered script stops once used up or when the client
    /// disconnects; a by-type script stops now. Panics with the first
    /// mismatch, including script steps the client never requested. After a
    /// mismatch, an ordered script also stops now.
    pub(crate) async fn finish(self) -> Vec<Value> {
        let Self {
            task,
            stop,
            mismatch,
            ..
        } = self;
        stop.notify_one();
        let requests = match task.await {
            Ok(requests) => requests,
            Err(error) => match error.try_into_panic() {
                Ok(panic) => std::panic::resume_unwind(panic),
                Err(error) => panic!("scripted OBS task failed: {error}"),
            },
        };
        // Panics with the recorded mismatch, if any.
        drop(mismatch);
        requests
    }
}

/// Fails the test with the recorded mismatch when dropped.
struct MismatchGuard(ScriptMismatch);

impl Drop for MismatchGuard {
    fn drop(&mut self) {
        let Some(mismatch) = self.0.take() else {
            return;
        };
        if std::thread::panicking() {
            // A second panic would abort the test binary; keep the cause
            // in the failing test's output instead.
            eprintln!("{mismatch}");
        } else {
            panic!("{mismatch}");
        }
    }
}

/// A client connected to a [`ScriptedObs`], with the client's OBS event
/// stream and the server that pushes events into it.
pub(crate) struct ScriptedSession {
    pub(crate) client: ObsClient,
    pub(crate) events: ObsEventStream,
    pub(crate) server: MockServer,
}

/// A loopback OBS that answers `GetVersion` (with PNG support) and then
/// follows its script.
pub(crate) struct ScriptedObs {
    script: Script,
    counts: RequestCounts,
    mismatch: ScriptMismatch,
    /// How long each reply waits after its request. Zero sends it at once.
    reply_delay: std::time::Duration,
}

impl ScriptedObs {
    /// Strict order: request N must be the Nth script entry.
    pub(crate) fn ordered(script: impl IntoIterator<Item = (&'static str, Reply)>) -> Self {
        Self::new(Script::Ordered(
            std::iter::once(handshake()).chain(script).collect(),
        ))
    }

    /// Match by `requestType`; each responder answers every request of its type.
    pub(crate) fn by_type(responders: impl IntoIterator<Item = (&'static str, Reply)>) -> Self {
        Self::new(Script::ByType(
            std::iter::once(handshake()).chain(responders).collect(),
        ))
    }

    fn new(script: Script) -> Self {
        Self {
            script,
            counts: RequestCounts::default(),
            mismatch: ScriptMismatch::default(),
            reply_delay: std::time::Duration::ZERO,
        }
    }

    /// Hold every reply for `delay` so overlapping requests share one wait.
    ///
    /// An ordered script still demands its next request type. A client that
    /// sends those requests together can arrive out of that order, so pair
    /// this with [`Self::by_type`]. A paused clock jumps to the next timer
    /// while a socket poll is pending, so the mock parks one millisecond
    /// between delayed steps. That park is long enough for the client to
    /// finish a batch or read one reply, and short of the request deadline.
    pub(crate) fn delaying_replies(mut self, delay: std::time::Duration) -> Self {
        self.reply_delay = delay;
        self
    }

    /// A handle that keeps counting after [`Self::connect`] consumes the server.
    pub(crate) fn counts(&self) -> RequestCounts {
        self.counts.clone()
    }

    /// Start the server and connect a real client to it.
    pub(crate) async fn connect(self) -> (ObsClient, MockServer) {
        let session = self.connect_with_events().await;
        (session.client, session.server)
    }

    /// [`Self::connect`], keeping the client's event stream for events the
    /// server pushes.
    pub(crate) async fn connect_with_events(self) -> ScriptedSession {
        let (listener, port) = wire::listen().await;
        let (ready_tx, ready_rx) = tokio::sync::oneshot::channel();
        let (feed, pushed) = unbounded_channel();
        let mismatch = MismatchGuard(self.mismatch.clone());
        let stop = Arc::new(Notify::new());
        let stopped = Arc::clone(&stop);
        let task = tokio::spawn(async move {
            let mut socket = wire::accept(listener).await;
            let requests = self.serve(&mut socket, pushed, &stopped).await;
            // Keep the socket open until `connect` returned, even for an empty
            // script; an error only means the test already dropped the client.
            let _ = ready_rx.await;
            requests
        });
        let (client, events) = super::connect_loopback(port).await.unwrap();
        ready_tx.send(()).unwrap();
        ScriptedSession {
            client,
            events,
            server: MockServer {
                task,
                feed,
                stop,
                mismatch,
            },
        }
    }

    async fn serve(
        mut self,
        socket: &mut MockSocket,
        pushed: UnboundedReceiver<Value>,
        stop: &Notify,
    ) -> Vec<Value> {
        if self.reply_delay.is_zero() {
            self.serve_immediate(socket, pushed, stop).await
        } else {
            self.serve_overlapping(socket, pushed, stop).await
        }
    }

    async fn serve_immediate(
        &mut self,
        socket: &mut MockSocket,
        mut pushed: UnboundedReceiver<Value>,
        stop: &Notify,
    ) -> Vec<Value> {
        let ends_on_finish = self.script.ends_on_finish();
        let mut requests = Vec::new();
        while !self.script.is_exhausted() {
            // A mismatched ordered script may never be used up, so `finish`
            // must be able to end it while the client is still connected.
            let stops_on_finish = ends_on_finish || self.mismatch.is_recorded();
            // A dropped feed disables its branch; requests keep being served.
            let request = tokio::select! {
                request = wire::next_request(socket) => request,
                Some(frame) = pushed.recv() => {
                    wire::send_json(socket, &frame).await;
                    continue;
                }
                () = stop.notified(), if stops_on_finish => break,
            };
            let Some(request) = request else {
                self.record_unrequested();
                break;
            };
            let reply = self.answer(&request);
            wire::send_json(socket, &wire::response(&request, &reply)).await;
            requests.push(request);
        }
        requests
    }

    /// Share one reply delay across the requests the client has already sent.
    async fn serve_overlapping(
        &mut self,
        socket: &mut MockSocket,
        mut pushed: UnboundedReceiver<Value>,
        stop: &Notify,
    ) -> Vec<Value> {
        let delay = self.reply_delay;
        let ends_on_finish = self.script.ends_on_finish();
        let mut requests = Vec::new();
        let mut due = Vec::new();
        // Set when a request joined the batch. The next idle yields so the
        // client can send the requests that read just unblocked, and only
        // the idle after that starts the shared delay.
        let mut batch_open = false;
        loop {
            if send_due_reply(socket, &mut due).await {
                // One frame per park. A burst stays unread while the clock
                // jumps to the request deadline.
                tokio::time::sleep(PAUSED_IO_GAP).await;
                continue;
            }
            if self.script.is_exhausted() && due.is_empty() {
                break;
            }
            let stops_on_finish = ends_on_finish || self.mismatch.is_recorded();
            let waiting = !due.is_empty();
            let incoming = tokio::select! {
                biased;
                request = wire::next_request(socket), if !self.script.is_exhausted() => {
                    Overlap::Request(request)
                }
                Some(frame) = pushed.recv() => Overlap::Event(frame),
                () = stop.notified(), if stops_on_finish => Overlap::Stop,
                () = tokio::time::sleep(PAUSED_IO_GAP), if waiting => Overlap::Idle,
            };
            match incoming {
                Overlap::Stop => break,
                Overlap::Event(frame) => wire::send_json(socket, &frame).await,
                Overlap::Idle if batch_open => {
                    batch_open = false;
                    tokio::task::yield_now().await;
                }
                Overlap::Idle => sleep_until_earliest(&due).await,
                Overlap::Request(None) => {
                    self.record_unrequested();
                    break;
                }
                Overlap::Request(Some(request)) => {
                    batch_open = true;
                    self.enqueue_delayed(&mut due, &mut requests, request, delay);
                }
            }
        }
        requests
    }

    fn record_unrequested(&self) {
        if let Some(unrequested) = self.script.unrequested() {
            self.mismatch.record(unrequested);
        }
    }

    fn enqueue_delayed(
        &mut self,
        due: &mut Vec<(tokio::time::Instant, Value)>,
        requests: &mut Vec<Value>,
        request: Value,
        delay: std::time::Duration,
    ) {
        let reply = self.answer(&request);
        let frame = wire::response(&request, &reply);
        due.push((tokio::time::Instant::now() + delay, frame));
        requests.push(request);
    }

    /// Counts `request` and picks its reply. A mismatch is recorded before
    /// its error reply goes out, so a client that saw the reply can rely on
    /// the record.
    fn answer(&mut self, request: &Value) -> Reply {
        let request_type = request["d"]["requestType"].as_str().unwrap();
        self.counts.record(request_type);
        self.script
            .next_reply(request_type)
            .unwrap_or_else(|mismatch| {
                let reply = Reply::Err {
                    code: MISMATCH_STATUS,
                    comment: mismatch.clone(),
                };
                self.mismatch.record(mismatch);
                reply
            })
    }
}

/// Gap that keeps a paused clock off the request deadline between socket steps.
const PAUSED_IO_GAP: std::time::Duration = std::time::Duration::from_millis(1);

enum Overlap {
    Request(Option<Value>),
    Event(Value),
    Stop,
    Idle,
}

async fn send_due_reply(
    socket: &mut MockSocket,
    due: &mut Vec<(tokio::time::Instant, Value)>,
) -> bool {
    let now = tokio::time::Instant::now();
    let Some(index) = due.iter().position(|(at, _)| *at <= now) else {
        return false;
    };
    let (_, frame) = due.remove(index);
    wire::send_json(socket, &frame).await;
    true
}

async fn sleep_until_earliest(due: &[(tokio::time::Instant, Value)]) {
    let Some(at) = due.iter().map(|(at, _)| *at).min() else {
        return;
    };
    tokio::time::sleep_until(at).await;
}

/// The `GetVersion` exchange `ObsClient::connect` performs first.
fn handshake() -> (&'static str, Reply) {
    ("GetVersion", Reply::Ok(wire::version(&["png"])))
}

/// [`ScriptedObs::ordered`] for a script where every request succeeds.
pub(crate) async fn mock_client(script: Vec<(&'static str, Value)>) -> (ObsClient, MockServer) {
    let script = script
        .into_iter()
        .map(|(request_type, data)| (request_type, Reply::Ok(data)));
    ScriptedObs::ordered(script).connect().await
}

/// Withhold every ordinary response while observing all requests until EOF.
pub(crate) async fn unresponsive_client() -> (
    ObsClient,
    tokio::sync::mpsc::UnboundedReceiver<Value>,
    JoinHandle<Vec<Value>>,
) {
    let (listener, port) = wire::listen().await;
    let (seen_tx, seen_rx) = tokio::sync::mpsc::unbounded_channel();
    let server = tokio::spawn(async move {
        let mut socket = wire::accept(listener).await;
        let version = wire::read_json(&mut socket).await;
        let reply = Reply::Ok(wire::version(&[]));
        wire::send_json(&mut socket, &wire::response(&version, &reply)).await;
        let mut requests = Vec::new();
        while let Some(request) = wire::next_request(&mut socket).await {
            // The test may stop watching early; keep recording regardless.
            let _ = seen_tx.send(request.clone());
            requests.push(request);
        }
        requests
    });
    let (client, _events) = super::connect_loopback(port).await.unwrap();
    (client, seen_rx, server)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::obs::testing::client_ext::ObsClientTestExt;
    use serde_json::json;

    #[tokio::test]
    async fn by_type_counts_each_request_type() {
        let obs = ScriptedObs::by_type([
            (
                "GetVideoSettings",
                Reply::Ok(
                    json!({"fpsNumerator":30,"fpsDenominator":1,"baseWidth":1920,"baseHeight":1080,"outputWidth":1920,"outputHeight":1080}),
                ),
            ),
            (
                "GetSourceScreenshot",
                Reply::Ok(json!({"imageData": crate::obs::client::png_data_uri(384, 216).0})),
            ),
        ]);
        let counts = obs.counts();
        let (client, server) = obs.connect().await;
        let not_cancelled = std::sync::atomic::AtomicBool::new(false);

        client
            .get_scene_thumbnail("Program", &not_cancelled)
            .await
            .unwrap();

        let counts = counts.snapshot();
        assert_eq!(counts["GetVersion"], 1);
        assert_eq!(counts["GetVideoSettings"], 1);
        assert_eq!(counts["GetSourceScreenshot"], 1);
        server.finish().await;
    }

    #[tokio::test]
    #[should_panic(expected = "scripted OBS expected GetSceneList, got SetCurrentProgramScene")]
    async fn finish_fails_on_an_out_of_order_request() {
        let (client, server) = ScriptedObs::ordered([("GetSceneList", Reply::Ok(json!({})))])
            .connect()
            .await;

        // The mismatch reply fails the call; `finish` is what must report it.
        let _ = client.set_current_program_scene("Program").await;
        drop(client);

        server.finish().await;
    }

    #[tokio::test]
    #[should_panic(expected = "scripted OBS expected GetSceneList, got SetCurrentProgramScene")]
    async fn finish_fails_on_an_out_of_order_request_while_the_client_is_connected() {
        let (client, server) = ScriptedObs::ordered([("GetSceneList", Reply::Ok(json!({})))])
            .connect()
            .await;

        assert!(client.set_current_program_scene("Program").await.is_err());

        // The script is never used up; `finish` must still end the server.
        server.finish().await;
    }

    #[tokio::test]
    #[should_panic(expected = "unscripted OBS request SetCurrentProgramScene")]
    async fn finish_fails_on_an_unscripted_request_while_the_client_is_connected() {
        let (client, server) = ScriptedObs::by_type([]).connect().await;

        assert!(client.set_current_program_scene("Program").await.is_err());

        server.finish().await;
    }

    #[tokio::test]
    #[should_panic(expected = "client disconnected before requesting [\"GetSceneList\"]")]
    async fn finish_fails_when_the_client_leaves_script_steps_unrequested() {
        let (client, server) = ScriptedObs::ordered([("GetSceneList", Reply::Ok(json!({})))])
            .connect()
            .await;

        drop(client);

        server.finish().await;
    }

    #[tokio::test]
    #[should_panic(expected = "unscripted OBS request SetCurrentProgramScene")]
    async fn dropping_the_server_reports_a_mismatch_already_seen() {
        let (client, server) = ScriptedObs::by_type([]).connect().await;

        let _ = client.set_current_program_scene("Program").await;

        drop(server);
    }

    #[tokio::test]
    async fn finish_returns_every_answered_request_when_the_script_matches() {
        let (client, server) =
            ScriptedObs::ordered([("SetCurrentProgramScene", Reply::Ok(json!({})))])
                .connect()
                .await;

        client.set_current_program_scene("Program").await.unwrap();

        let requests = server.finish().await;
        assert_eq!(requests.len(), 2);
    }
}

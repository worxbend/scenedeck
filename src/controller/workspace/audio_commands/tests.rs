use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;
use tokio::time::timeout;

use super::{AudioCommandQueue, AudioJob};
use crate::controller::event_sender::EventSender;
use crate::controller::runtime::budgets::AUDIO_TASK_CAPACITY;
use crate::controller::runtime::single_flight::Worker;
use crate::controller::test_support::events::TEST_DEADLINE;
use crate::domain::audio::command::AudioCommand;
use crate::domain::audio::gain::VolumeDb;
use crate::domain::kernel::scope::ProductionScope;

fn job(command: AudioCommand) -> AudioJob {
    AudioJob {
        command,
        scope: ProductionScope::default(),
        ticket: 0,
        tx: EventSender::new(std::sync::mpsc::sync_channel(1).0),
    }
}

fn volume(db: f64) -> AudioCommand {
    AudioCommand::Volume {
        input: "Mic".into(),
        db: VolumeDb::clamped(db),
    }
}

fn mute(input: &str) -> AudioCommand {
    AudioCommand::Mute {
        input: input.into(),
        muted: true,
    }
}

type Spawn = Box<dyn FnOnce(Worker<AudioJob>) -> Option<JoinHandle<()>>>;

/// A worker that reports each command it takes to `taken`, and after its
/// first one waits until the returned sender fires or drops.
fn held_worker(taken: UnboundedSender<AudioCommand>) -> (oneshot::Sender<()>, Spawn) {
    let (release, held) = oneshot::channel::<()>();
    let spawn: Spawn = Box::new(move |mut jobs| {
        Some(tokio::spawn(async move {
            let Some(first) = jobs.next() else {
                return;
            };
            taken.send(first.command).unwrap();
            // A dropped sender releases the worker as well.
            let _ = held.await;
            while let Some(job) = jobs.next() {
                taken.send(job.command).unwrap();
            }
        }))
    });
    (release, spawn)
}

fn no_worker() -> Spawn {
    Box::new(|_| panic!("this command must not start a worker"))
}

/// Every command taken until all workers reporting to `taken` ended.
async fn all_taken(mut taken: UnboundedReceiver<AudioCommand>) -> Vec<AudioCommand> {
    timeout(TEST_DEADLINE, async {
        let mut commands = Vec::new();
        while let Some(command) = taken.recv().await {
            commands.push(command);
        }
        commands
    })
    .await
    .unwrap()
}

#[tokio::test]
async fn the_newest_waiting_command_replaces_older_waiting_ones() {
    let mut queue = AudioCommandQueue::default();
    let (taken_tx, mut taken) = unbounded_channel();
    let (release, worker) = held_worker(taken_tx);
    queue.offer(job(volume(0.0)), worker);
    assert_eq!(taken.recv().await, Some(volume(0.0)));

    queue.offer(job(volume(-6.0)), no_worker());
    queue.offer(job(volume(-100.0)), no_worker());
    release.send(()).unwrap();

    assert_eq!(all_taken(taken).await, [volume(-100.0)]);
}

#[tokio::test]
async fn another_setting_of_the_same_input_gets_its_own_worker() {
    let mut queue = AudioCommandQueue::default();
    let (taken_tx, mut taken) = unbounded_channel();
    let (_release_mute, mute_worker) = held_worker(taken_tx.clone());
    queue.offer(job(mute("Mic")), mute_worker);
    assert_eq!(taken.recv().await, Some(mute("Mic")));

    let (_release_volume, volume_worker) = held_worker(taken_tx);
    queue.offer(job(volume(0.0)), volume_worker);

    assert_eq!(taken.recv().await, Some(volume(0.0)));
}

#[tokio::test]
async fn a_worker_holds_its_place_under_the_cap_until_its_task_ends() {
    let mut queue = AudioCommandQueue::default();
    let (taken_tx, mut taken) = unbounded_channel();
    let mut releases = Vec::new();
    for input in 1..AUDIO_TASK_CAPACITY {
        let (release, worker) = held_worker(taken_tx.clone());
        queue.offer(job(mute(&format!("Mic {input}"))), worker);
        releases.push(release);
    }
    let (last_tx, last_taken) = unbounded_channel();
    let (release_last, last_worker) = held_worker(last_tx);
    queue.offer(job(mute("Last mic")), last_worker);
    for _ in 1..AUDIO_TASK_CAPACITY {
        assert!(taken.recv().await.is_some());
    }

    queue.discard_pending();
    queue.offer(job(mute("Late mic")), no_worker());

    release_last.send(()).unwrap();
    assert_eq!(all_taken(last_taken).await, [mute("Last mic")]);
    let (_release_late, late_worker) = held_worker(taken_tx);
    queue.offer(job(mute("Late mic")), late_worker);
    assert_eq!(taken.recv().await, Some(mute("Late mic")));
}

#[tokio::test]
async fn a_command_past_the_worker_cap_is_handed_back() {
    let mut queue = AudioCommandQueue::default();
    let (taken_tx, mut taken) = unbounded_channel();
    let mut releases = Vec::new();
    for input in 0..AUDIO_TASK_CAPACITY {
        let (release, worker) = held_worker(taken_tx.clone());
        assert!(queue
            .offer(job(mute(&format!("Mic {input}"))), worker)
            .is_none());
        releases.push(release);
    }
    for _ in 0..AUDIO_TASK_CAPACITY {
        assert!(taken.recv().await.is_some());
    }
    let refused = queue.offer(job(mute("Late mic")), no_worker());
    assert_eq!(refused.map(|job| job.command), Some(mute("Late mic")));
    let refused = queue.offer(job(mute("Closed mic")), Box::new(|_| None));
    assert_eq!(refused.map(|job| job.command), Some(mute("Closed mic")));
}

#[tokio::test]
async fn a_stale_audio_write_is_finished_without_being_acknowledged() {
    use std::sync::atomic::AtomicU64;
    use std::sync::{Arc, Mutex};

    use crate::controller::event::AppEvent;
    use crate::controller::event_sender::EventSender;
    use crate::controller::lifecycle::SessionScope;
    use crate::controller::test_support::events::recv_event;
    use crate::domain::kernel::scope::ProductionScope;
    use crate::obs::testing::stateful::{Request, StatefulObs};

    use super::AudioWorker;

    let mock = StatefulObs::default().connect().await;
    let scope = SessionScope::initial(Arc::new(Mutex::new(None)));
    assert!(scope.install(mock.client.clone()));
    let (tx, rx) = std::sync::mpsc::sync_channel(8);
    let events = EventSender::new(tx);
    let sender = events.scoped(&scope);
    // Retirement is published on the unscoped queue. A sender still bound to
    // the scope discards the audit once that scope is no longer active.
    let publish = tokio::spawn({
        let scope = scope.clone();
        async move { scope.publish_retirements(events).await }
    });
    AudioWorker {
        client: mock.client.clone(),
        cancellation: Arc::new(AtomicU64::new(1)),
    }
    .run(AudioJob {
        command: mute("Mic"),
        scope: ProductionScope {
            endpoint: mock.client.endpoint().to_owned(),
            collection: "Show".into(),
        },
        ticket: 0,
        tx: sender,
    })
    .await;
    assert!(
        matches!(rx.try_recv(), Err(std::sync::mpsc::TryRecvError::Empty)),
        "an unsent audio write must not report a failure"
    );
    scope.retire();
    let AppEvent::SessionRetired(terminal) = recv_event(&rx).await else {
        panic!("expected the session retirement");
    };
    assert_eq!(terminal.operations.len(), 1);
    let operation = &terminal.operations[0];
    assert!(!operation.dispatched);
    assert!(!operation.acknowledged);
    assert!(operation.completed);
    assert!(operation.failure.is_none());
    publish.abort();
    let log = mock.stop().await;
    assert_eq!(log.count(Request::SetInputMute), 0);
}

#[tokio::test]
async fn a_refused_audio_command_names_journal_full_and_inactive() {
    use std::sync::atomic::AtomicU64;
    use std::sync::{Arc, Mutex};

    use crate::controller::event::AppEvent;
    use crate::controller::lifecycle::{OperationKind, SessionScope};
    use crate::controller::runtime::budgets::JOURNAL_CAPACITY;
    use crate::controller::test_support::events::recv_event;
    use crate::domain::kernel::scope::ProductionScope;
    use crate::fl;
    use crate::infra::i18n::LANGUAGE_LOADER;
    use crate::obs::testing::stateful::{Request, StatefulObs};

    use super::AudioWorker;

    let mock = StatefulObs::default().connect().await;
    let scope = SessionScope::initial(Arc::new(Mutex::new(None)));
    assert!(scope.install(mock.client.clone()));
    let (tx, rx) = std::sync::mpsc::sync_channel(8);
    let events = EventSender::new(tx);
    let sender = events.scoped(&scope);
    for _ in 0..JOURNAL_CAPACITY {
        assert!(scope
            .operation(OperationKind::Audio, "fixture".into())
            .is_ok());
    }

    let run = |tx| async {
        AudioWorker {
            client: mock.client.clone(),
            cancellation: Arc::new(AtomicU64::new(0)),
        }
        .run(AudioJob {
            command: mute("Mic"),
            scope: ProductionScope {
                endpoint: mock.client.endpoint().to_owned(),
                collection: "Show".into(),
            },
            ticket: 0,
            tx,
        })
        .await;
    };
    run(sender.clone()).await;
    let AppEvent::WorkspaceAudioFailed(detail) = recv_event(&rx).await else {
        panic!("a full journal must report an audio failure");
    };
    assert_eq!(
        detail,
        fl!(LANGUAGE_LOADER, "controller-workspace-admission-full")
    );

    scope.retire();
    run(sender).await;
    let AppEvent::WorkspaceAudioFailed(detail) = recv_event(&rx).await else {
        panic!("an inactive session must report an audio failure");
    };
    assert_eq!(detail, fl!(LANGUAGE_LOADER, "controller-not-connected"));
    assert_eq!(mock.stop().await.count(Request::SetInputMute), 0);
}

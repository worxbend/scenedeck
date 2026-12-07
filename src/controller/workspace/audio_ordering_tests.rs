//! Audio commands for one input audio setting reach OBS one at a time, in
//! send order, each judged by the scope it was sent in. Cancelling them
//! never frees the audio task cap early, and a workspace read neither
//! cancels nor drops them.

use std::sync::mpsc;
use std::sync::{Arc, Mutex};

use futures_util::FutureExt;
use tokio::runtime::Handle;
use tokio::time::timeout;

use super::WorkspaceController;
use crate::controller::event::AppEvent;
use crate::controller::lifecycle::SessionScope;
use crate::controller::runtime::budgets::AUDIO_TASK_CAPACITY;
use crate::controller::test_support::events::{recv_event, TEST_DEADLINE};
use crate::controller::test_support::workspace::{binding, request};
use crate::domain::audio::command::AudioCommand;
use crate::fl;
use crate::infra::i18n::LANGUAGE_LOADER;
use crate::obs::client::ObsClient;
use crate::obs::testing::stateful::{Request, RequestLog, StatefulObs, StatefulSession, When};

/// A workspace controller whose session scope holds `client`.
fn connected_workspace(
    client: &ObsClient,
) -> (SessionScope, WorkspaceController, mpsc::Receiver<AppEvent>) {
    let slot = Arc::new(Mutex::new(None));
    let scope = SessionScope::initial(slot.clone()).next();
    assert!(scope.install(client.clone()));
    let (tx, events) = mpsc::sync_channel(32);
    let mut workspace = WorkspaceController::new(Handle::current(), tx, slot);
    workspace.set_scope(scope.clone());
    (scope, workspace, events)
}

fn mute(input: &str, muted: bool) -> AudioCommand {
    AudioCommand::Mute {
        input: input.into(),
        muted,
    }
}

/// The `inputMuted` value of each mute write OBS received, in arrival order.
fn muted_writes(frames: &RequestLog) -> Vec<bool> {
    frames
        .data(Request::SetInputMute)
        .into_iter()
        .map(|data| data["inputMuted"].as_bool().unwrap())
        .collect()
}

/// Releases held replies until every task of `scope` ended. A released reply
/// frees a client request slot, so a later held request arrives only then.
async fn release_until_quiet(mock: &StatefulSession, scope: &SessionScope) {
    timeout(TEST_DEADLINE, async {
        while scope.quiesce().now_or_never().is_none() {
            mock.release_all().await;
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn writes_for_one_input_audio_setting_reach_obs_in_send_order() {
    let mut mock = StatefulObs::default()
        .hold(Request::GetSceneCollectionList, When::Nth(1))
        .connect()
        .await;
    let (scope, mut workspace, _events) = connected_workspace(&mock.client);

    workspace.audio(binding(&mock.client), mute("Mic", true));
    mock.wait(Request::GetSceneCollectionList, 1).await;
    workspace.audio(binding(&mock.client), mute("Mic", false));
    release_until_quiet(&mock, &scope).await;
    scope.retire();

    let frames = mock.stop().await;
    let scope_read_then_write = [Request::GetSceneCollectionList, Request::SetInputMute];
    assert_eq!(
        frames.matching(&scope_read_then_write),
        [scope_read_then_write, scope_read_then_write].concat(),
        "the second write waits until the first one ended"
    );
    assert_eq!(muted_writes(&frames), [true, false]);
}

#[tokio::test]
async fn cancelling_audio_in_flight_does_not_free_the_task_cap() {
    let mut mock = (1..=AUDIO_TASK_CAPACITY)
        .fold(StatefulObs::default(), |mock, nth| {
            mock.hold(Request::GetSceneCollectionList, When::Nth(nth))
        })
        .connect()
        .await;
    let (scope, mut workspace, events) = connected_workspace(&mock.client);
    for input in 0..AUDIO_TASK_CAPACITY {
        workspace.audio(binding(&mock.client), mute(&format!("Mic {input}"), true));
    }
    mock.wait(Request::GetSceneCollectionList, 1).await;

    workspace.cancel();
    workspace.audio(binding(&mock.client), mute("Late mic", true));
    let AppEvent::WorkspaceAudioFailed(detail) = recv_event(&events).await else {
        panic!("a command past the audio cap must report a failure");
    };
    assert_eq!(
        detail,
        fl!(LANGUAGE_LOADER, "controller-command-capacity-full")
    );
    release_until_quiet(&mock, &scope).await;
    scope.retire();

    let frames = mock.stop().await;
    assert_eq!(
        frames.count(Request::GetSceneCollectionList),
        AUDIO_TASK_CAPACITY,
        "the command over the cap never started"
    );
    assert_eq!(frames.count(Request::SetInputMute), 0);
}

#[tokio::test]
async fn a_workspace_read_keeps_queued_audio_commands() {
    let mut mock = StatefulObs::default()
        .hold(Request::GetSceneCollectionList, When::Nth(1))
        .connect()
        .await;
    let (scope, mut workspace, _events) = connected_workspace(&mock.client);

    workspace.audio(binding(&mock.client), mute("Mic", true));
    mock.wait(Request::GetSceneCollectionList, 1).await;
    workspace.audio(binding(&mock.client), mute("Mic", false));
    workspace.request(request(&mock.client), None, None);
    release_until_quiet(&mock, &scope).await;
    scope.retire();

    assert_eq!(muted_writes(&mock.stop().await), [true, false]);
}

#[tokio::test]
async fn a_command_queued_after_a_collection_change_is_judged_by_the_new_collection() {
    let mut mock = StatefulObs::default()
        .hold(Request::GetSceneCollectionList, When::Nth(1))
        .connect()
        .await;
    let (scope, mut workspace, _events) = connected_workspace(&mock.client);

    workspace.audio(binding(&mock.client), mute("Mic", true));
    mock.wait(Request::GetSceneCollectionList, 1).await;
    scope.advance_collection();
    workspace.audio(binding(&mock.client), mute("Mic", false));
    release_until_quiet(&mock, &scope).await;
    scope.retire();

    assert_eq!(muted_writes(&mock.stop().await), [false]);
}

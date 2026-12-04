//! Profile and scene collection selection routed through `AppController`:
//! a selection the controller refuses still tells the operator why.

use std::sync::mpsc;

use tokio::runtime::Handle;

use crate::controller::app_controller::AppController;
use crate::controller::command::AppCommand;
use crate::controller::event::{AppEvent, FailedOperation};
use crate::controller::runtime::budgets::TASK_CAPACITY;
use crate::controller::test_support::deps::dependencies;
use crate::controller::test_support::events::recv_event;
use crate::fl;
use crate::infra::error::AppError;
use crate::infra::i18n::LANGUAGE_LOADER;
use crate::obs::testing::stateful::StatefulObs;

fn selections() -> [(AppCommand, FailedOperation); 2] {
    [
        (
            AppCommand::SetCurrentProfile("Backup".into()),
            FailedOperation::Profile,
        ),
        (
            AppCommand::SetCurrentSceneCollection("Rehearsal".into()),
            FailedOperation::Collection,
        ),
    ]
}

fn refusal(event: AppEvent) -> (FailedOperation, AppError) {
    match event {
        AppEvent::CommandFailed { operation, error } => (operation, error),
        other => panic!("expected CommandFailed, got {other:?}"),
    }
}

#[tokio::test]
async fn a_selection_while_disconnected_is_published_as_not_connected() {
    let (tx, rx) = mpsc::sync_channel(16);
    let mut controller = AppController::with_dependencies(Handle::current(), tx, dependencies());

    for (command, expected) in selections() {
        controller.handle(command);

        let (operation, error) = refusal(recv_event(&rx).await);
        assert_eq!(operation, expected);
        assert!(
            matches!(&error, AppError::Connection(detail)
                if *detail == fl!(LANGUAGE_LOADER, "controller-not-connected")),
            "unexpected refusal: {error:?}"
        );
    }
    controller.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_selection_at_command_capacity_is_published_as_busy() {
    let mock = StatefulObs::default().connect().await;
    let (tx, rx) = mpsc::sync_channel(16);
    let mut controller = AppController::with_dependencies(Handle::current(), tx, dependencies());
    let scope = controller.session_scope();
    assert!(scope.install(mock.client.clone()));
    for _ in 0..TASK_CAPACITY {
        scope
            .spawn(&Handle::current(), std::future::pending())
            .unwrap();
    }

    for (command, expected) in selections() {
        controller.handle(command);

        let (operation, error) = refusal(recv_event(&rx).await);
        assert_eq!(operation, expected);
        assert!(
            matches!(&error, AppError::Request(detail)
                if *detail == fl!(LANGUAGE_LOADER, "controller-command-capacity-full")),
            "unexpected refusal: {error:?}"
        );
    }
    controller.shutdown().await.unwrap();
    mock.stop().await;
}

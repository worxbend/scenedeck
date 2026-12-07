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

#[tokio::test]
async fn a_refused_collection_change_leaves_the_in_flight_thumbnail_running() {
    use crate::domain::kernel::identity::SceneName;
    use crate::domain::kernel::scope::ProductionScope;
    use crate::domain::revision::Generation;
    use crate::domain::workspace::request::ThumbnailRequest;
    use crate::obs::testing::stateful::{Request, When};

    let mut mock = StatefulObs::default()
        .hold(Request::GetSceneCollectionList, When::Always)
        .connect()
        .await;
    let (tx, rx) = mpsc::sync_channel(16);
    let mut controller = AppController::with_dependencies(Handle::current(), tx, dependencies());
    let scope = controller.session_scope();
    assert!(scope.install(mock.client.clone()));
    controller.handle(AppCommand::CaptureThumbnail(ThumbnailRequest {
        epoch: Generation::default(),
        generation: Generation::default(),
        scope: ProductionScope {
            endpoint: mock.client.endpoint().to_owned(),
            collection: "Show".into(),
        },
        scene: SceneName::from("Program"),
    }));
    mock.wait(Request::GetSceneCollectionList, 1).await;
    for _ in 0..TASK_CAPACITY {
        scope
            .spawn(&Handle::current(), std::future::pending())
            .unwrap();
    }

    controller.handle(AppCommand::SetCurrentSceneCollection("Rehearsal".into()));
    mock.release(Request::GetSceneCollectionList).await;

    let mut refusal = None;
    let mut thumbnail = None;
    while refusal.is_none() || thumbnail.is_none() {
        match recv_event(&rx).await {
            AppEvent::CommandFailed { operation, error } => refusal = Some((operation, error)),
            AppEvent::ThumbnailLoaded { result, .. } => thumbnail = Some(result),
            other => panic!("unexpected event: {other:?}"),
        }
    }
    let (operation, error) = refusal.expect("capacity refusal");
    assert_eq!(operation, FailedOperation::Collection);
    assert!(
        matches!(&error, AppError::Request(detail)
            if *detail == fl!(LANGUAGE_LOADER, "controller-command-capacity-full")),
        "unexpected refusal: {error:?}"
    );
    let error = thumbnail
        .expect("thumbnail finished")
        .expect_err("the mock refuses the screenshot");
    assert_ne!(error, "Thumbnail cancelled");
    controller.shutdown().await.unwrap();
    mock.stop().await;
}

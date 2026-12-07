//! OBS refresh helpers and event-stream orchestration.

use crate::controller::event_sender::EventSender;
use crate::controller::output_controller::refresh_output_statuses;
use crate::controller::runtime::budgets::REQUEST_BUDGET;
use crate::fl;
use crate::infra::i18n::LANGUAGE_LOADER;
use crate::infra::perf::{self, Counter};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::controller::event::{AppEvent, FailedOperation};
use crate::domain::kernel::identity::SceneName;
use crate::domain::outputs::output::OutputKind;
use crate::infra::error::AppError;
use crate::obs::client::ObsClient;
use crate::obs::event::{ObsEvent, ObsEventStream, StreamStep};
use crate::obs::SceneAudioFilter;
use crate::presentation::error::{retirement_message, user_message};

mod stats_poll;

use stats_poll::run_stats_poll_loop;
pub(crate) use stats_poll::{refresh_obs_stats, BitrateSample};

// ── Shared OBS refresh helpers ────────────────────────────────────────────────

pub(crate) async fn publish_profiles_after(
    operation: Result<(), AppError>,
    client: &ObsClient,
    tx: &EventSender,
) {
    if let Err(error) = operation {
        let _ = tx
            .send(AppEvent::CommandFailed {
                operation: FailedOperation::Profile,
                error,
            })
            .await;
        return;
    }
    publish_list(
        client.get_profiles().await,
        tx,
        AppEvent::ProfilesUpdated,
        FailedOperation::ProfileReadback,
    )
    .await;
}

async fn publish_list<T>(
    read: Result<T, AppError>,
    tx: &EventSender,
    success: impl FnOnce(T) -> AppEvent,
    failed: FailedOperation,
) {
    let event = match read {
        Ok(value) => success(value),
        Err(error) => AppEvent::CommandFailed {
            operation: failed,
            error,
        },
    };
    let _ = tx.send(event).await;
}

/// Publish the outcome of a scene-collection switch: on success, reread the
/// profile and collection lists and the live data under the stored audio
/// filter; on failure, report which step failed.
///
/// When the switch landed but the stored audio filter is unusable, the
/// readback is skipped and reported instead of applying a default filter.
pub(crate) async fn refresh_after_collection_change(
    operation: Result<(), AppError>,
    client: &ObsClient,
    tx: &EventSender,
    audio_filter: Result<Vec<String>, AppError>,
) {
    let failure = match (operation, audio_filter) {
        (Ok(()), Ok(audio_filter)) => {
            refresh_profile_and_collection_lists(client, tx).await;
            refresh_live_data(client, tx, &audio_filter).await;
            return;
        }
        (Err(error), _) => AppEvent::CommandFailed {
            operation: FailedOperation::Collection,
            error,
        },
        (Ok(()), Err(error)) => AppEvent::CommandFailed {
            operation: FailedOperation::CollectionReadback,
            error,
        },
    };
    let _ = tx.send(failure).await;
}

pub(crate) async fn refresh_profile_and_collection_lists(client: &ObsClient, tx: &EventSender) {
    publish_list(
        client.get_profiles().await,
        tx,
        AppEvent::ProfilesUpdated,
        FailedOperation::ProfileReadback,
    )
    .await;
    publish_list(
        client.get_scene_collections().await,
        tx,
        AppEvent::SceneCollectionsUpdated,
        FailedOperation::CollectionReadback,
    )
    .await;
}

pub(crate) async fn refresh_live_data(
    client: &ObsClient,
    tx: &EventSender,
    audio_filter: &[String],
) {
    refresh_live_data_if(client, tx, audio_filter, &|| true).await;
}

fn invalidate_graph(client: &ObsClient, tx: &EventSender) -> AppEvent {
    let revision = client.next_observation();
    if let Some(scope) = tx.session_scope() {
        scope.observe_graph_revision(revision);
    }
    AppEvent::Observation {
        revision,
        event: Box::new(AppEvent::GraphInvalidated),
    }
}

async fn refresh_live_data_if(
    client: &ObsClient,
    tx: &EventSender,
    audio_filter: &[String],
    valid: &(impl Fn() -> bool + Sync),
) {
    let invalidated = invalidate_graph(client, tx);
    let revision = if let AppEvent::Observation { revision, .. } = &invalidated {
        *revision
    } else {
        let _ = tx.send(invalidated).await;
        return;
    };
    let _ = tx.send(invalidated).await;
    let graph_is_current = || {
        valid()
            && tx.accepts_current_scope()
            && tx
                .session_scope()
                .is_none_or(|scope| scope.graph_revision() == revision)
    };
    let graph = match client.get_scene_inventory().await {
        Ok(inv) => {
            let scene_names: Vec<_> = inv.scenes.iter().map(|s| s.id.clone()).collect();
            let current_scene = inv.current_id.clone();
            let _ = tx
                .send(AppEvent::Observation {
                    revision,
                    event: Box::new(AppEvent::SceneInventoryUpdated(inv)),
                })
                .await;

            refresh_scene_audio(client, tx, current_scene.as_ref(), audio_filter).await;
            client.get_scene_graph(&scene_names).await
        }
        Err(error) => Err(error),
    };
    if graph_is_current() {
        let event = match graph {
            Ok(graph) => AppEvent::GraphUpdated(graph),
            Err(error) => AppEvent::GraphFailed(error),
        };
        let _ = tx
            .send_if(
                AppEvent::Observation {
                    revision,
                    event: Box::new(event),
                },
                &graph_is_current,
            )
            .await;
    }
}

async fn refresh_scene_audio(
    client: &ObsClient,
    tx: &EventSender,
    scene: Option<&SceneName>,
    audio_filter: &[String],
) {
    let revision = client.next_observation();
    let _ = tx
        .send(AppEvent::Observation {
            revision,
            event: Box::new(AppEvent::ActiveAudioLoading {
                scene: scene.cloned(),
            }),
        })
        .await;
    let result = match scene {
        Some(scene) => {
            let filter = SceneAudioFilter::new(audio_filter);
            client.get_scene_audio_inputs(scene, &filter).await
        }
        .map_err(|error| user_message(&error)),
        None => Ok(Vec::new()),
    };
    let _ = tx
        .send(AppEvent::Observation {
            revision,
            event: Box::new(AppEvent::ActiveAudioObserved {
                scene: scene.cloned(),
                result,
            }),
        })
        .await;
}

/// The Program scene could not be read. Do not publish an empty Ready mixer.
async fn publish_program_audio_failure(client: &ObsClient, tx: &EventSender, message: &str) {
    let _ = tx
        .send(AppEvent::WorkspaceAudioFailed(message.to_string()))
        .await;
    let revision = client.next_observation();
    let _ = tx
        .send(AppEvent::Observation {
            revision,
            event: Box::new(AppEvent::ActiveAudioLoading { scene: None }),
        })
        .await;
    let _ = tx
        .send(AppEvent::Observation {
            revision,
            event: Box::new(AppEvent::ActiveAudioObserved {
                scene: None,
                result: Err(message.to_string()),
            }),
        })
        .await;
}

// ── Session event loop ────────────────────────────────────────────────────────

struct RefreshInvalidation {
    revision: tokio::sync::watch::Sender<u64>,
    announced: AtomicBool,
    audio_scene: tokio::sync::watch::Sender<Option<SceneName>>,
}

impl Default for RefreshInvalidation {
    fn default() -> Self {
        Self {
            revision: tokio::sync::watch::channel(0).0,
            announced: AtomicBool::new(false),
            audio_scene: tokio::sync::watch::channel(None).0,
        }
    }
}

impl RefreshInvalidation {
    fn invalidate(&self) -> bool {
        self.revision.send_modify(|revision| {
            *revision = revision.checked_add(1).expect("refresh revision exhausted");
        });
        !self.announced.swap(true, Ordering::AcqRel)
    }
}

async fn refresh_worker(
    client: &ObsClient,
    tx: &EventSender,
    audio_filter: &[String],
    dirty: &RefreshInvalidation,
) -> Result<(), AppError> {
    let version = client.get_version().await?;
    tx.send(AppEvent::Connected(version))
        .await
        .map_err(|()| AppError::Connection("UI event receiver closed".into()))?;
    let mut revisions = dirty.revision.subscribe();
    let mut audio_scenes = dirty.audio_scene.subscribe();
    let mut full_refresh = true;
    loop {
        let scan_tx = tx.fresh();
        if full_refresh {
            let scan_revision = *revisions.borrow_and_update();
            audio_scenes.borrow_and_update();
            dirty.announced.store(false, Ordering::Release);
            refresh_profile_and_collection_lists(client, &scan_tx).await;
            refresh_output_statuses(client, &scan_tx)
                .await
                .publish(&scan_tx)
                .await;
            refresh_live_data_if(client, &scan_tx, audio_filter, &|| {
                *dirty.revision.borrow() == scan_revision
            })
            .await;
        } else {
            let scene = audio_scenes.borrow_and_update().clone();
            // Visibility can change in a nested scene. Read the current
            // Program once, without invalidating/rebuilding topology.
            match scene {
                Some(scene) => {
                    refresh_scene_audio(client, &scan_tx, Some(&scene), audio_filter).await;
                }
                None => match client.get_scene_inventory().await {
                    Ok(inventory) => {
                        refresh_scene_audio(
                            client,
                            &scan_tx,
                            inventory.current_id.as_ref(),
                            audio_filter,
                        )
                        .await;
                    }
                    Err(error) => {
                        publish_program_audio_failure(client, &scan_tx, &user_message(&error))
                            .await;
                    }
                },
            }
        }
        // Every invalidation during the scan is folded into one follow-up scan.
        tokio::select! {
            biased;
            changed = revisions.changed() => {
                if changed.is_err() { return Ok(()); }
                full_refresh = true;
            }
            changed = audio_scenes.changed() => {
                if changed.is_err() { return Ok(()); }
                full_refresh = false;
            }
        }
    }
}

// A bounded handoff keeps safety invalidation at transport ingress independent
// of GTK backpressure. Overflow retires the connection rather than dropping
// evidence, growing an unbounded queue, or trusting a missed mode notification.
pub(crate) const TRANSPORT_PUBLICATION_CAPACITY: usize = 64;

fn enqueue_transport_publication(
    pending: &tokio::sync::mpsc::Sender<(EventSender, AppEvent)>,
    client: &ObsClient,
    tx: &EventSender,
    event: AppEvent,
) -> bool {
    if pending.try_send((tx.fresh(), event)).is_ok() {
        return true;
    }
    tx.terminal_reason(fl!(LANGUAGE_LOADER, "controller-publication-backlog"));
    client.retire();
    false
}

/// Pump transport events independently of bootstrap, graph/audio scans and stats.
pub(crate) async fn run_event_loop(
    client: ObsClient,
    mut events: ObsEventStream,
    tx: EventSender,
    audio_filter: Vec<String>,
    bitrate_sample: BitrateSample,
) {
    let dirty = RefreshInvalidation::default();
    let worker = refresh_worker(&client, &tx, &audio_filter, &dirty);
    let poll = run_stats_poll_loop(client.clone(), tx.clone(), bitrate_sample);
    let (pending, mut publications) =
        tokio::sync::mpsc::channel::<(EventSender, AppEvent)>(TRANSPORT_PUBLICATION_CAPACITY);
    let publisher = async {
        while let Some((sender, event)) = publications.recv().await {
            // A collection change can supersede an already queued publication.
            // That is not a transport failure; a closed current UI receiver is.
            if sender.send(event).await.is_err() && sender.accepts_current_scope() {
                return;
            }
        }
    };
    tokio::pin!(worker, poll, publisher);
    loop {
        let step = tokio::select! {
            outcome = &mut worker => {
                // No ingress is consumed while a terminal error waits for GTK.
                // Fence the connection first, so no delayed mutation can use it.
                client.retire();
                if let Err(error) = outcome { let _ = tx.send(AppEvent::Error(error)).await; }
                break;
            }
            () = &mut poll => break,
            () = &mut publisher => break,
            () = client.wait_retired() => break,
            step = events.next(&client, REQUEST_BUDGET) => step,
        };
        let event = match step {
            StreamStep::Event(event) => event,
            StreamStep::Closed(error) => break remember_closed(&tx, error),
            StreamStep::Lagged(_) => {
                if !resynchronize(&client, &tx, &pending, &dirty) {
                    break;
                }
                continue;
            }
        };
        let mut graph_invalidation = None;
        let publication = match event {
            ObsEvent::StudioModeChanged(enabled) => {
                // Fence accepted clicks independently of bounded UI publication.
                // OBS has no atomic mode-and-scene operation: a mode change not
                // yet received here can still race an already admitted write.
                if let Some(scope) = tx.session_scope() {
                    scope.invalidate_scene_activation();
                }
                Some(AppEvent::StudioModeChanged(enabled))
            }
            ObsEvent::VirtualCameraChanged(active) => Some(AppEvent::VirtualCameraChanged(active)),
            ObsEvent::ControlsChanged => Some(AppEvent::WorkspaceValuesChanged),
            ObsEvent::SceneItemVisibilityChanged => {
                dirty.audio_scene.send_replace(None);
                Some(AppEvent::WorkspaceValuesChanged)
            }
            ObsEvent::CollectionChanging => {
                tx.advance_collection();
                graph_invalidation = Some(invalidate_graph(&client, &tx.fresh()));
                Some(AppEvent::WorkspaceScopeChanging)
            }
            ObsEvent::ReplaySaved(path) => Some(AppEvent::ReplaySaved(path)),
            ObsEvent::StreamStatusUpdated(status) => Some(observation(
                &client,
                AppEvent::OutputStatusUpdated(
                    OutputKind::Stream,
                    status,
                    std::time::Instant::now(),
                ),
            )),
            ObsEvent::RecordStatusUpdated(status) => Some(observation(
                &client,
                AppEvent::OutputStatusUpdated(
                    OutputKind::Record,
                    status,
                    std::time::Instant::now(),
                ),
            )),
            ObsEvent::CurrentProgramSceneChanged(scene) => {
                dirty
                    .audio_scene
                    .send_replace(Some(scene.name.clone().into()));
                Some(observation(
                    &client,
                    AppEvent::CurrentSceneChanged(scene.name.into()),
                ))
            }
            ObsEvent::InputMuteChanged { input, muted } => Some(observation(
                &client,
                AppEvent::InputMuteChanged {
                    input: input.name.into(),
                    muted,
                },
            )),
            ObsEvent::InputVolumeChanged {
                input,
                volume_mul,
                volume_db,
            } => Some(observation(
                &client,
                AppEvent::InputVolumeChanged {
                    input: input.name.into(),
                    volume_mul: volume_mul.into(),
                    volume_db: volume_db.into(),
                },
            )),
            ObsEvent::InputLevelsUpdated(levels) => {
                let frame = AppEvent::InputLevelsUpdated {
                    levels,
                    observed_at: std::time::Instant::now(),
                };
                // Meter frames are droppable by contract; the next frame replaces this one.
                if tx.fresh().try_send(frame).is_err() {
                    perf::count(Counter::MeterFrameDropped);
                }
                None
            }
            ObsEvent::SceneRenamed { uuid, old, new } => {
                if let Some(scope) = tx.session_scope() {
                    scope.observe_graph_revision(client.next_observation());
                    scope.invalidate_scene_activation();
                }
                dirty.invalidate();
                graph_invalidation = Some(invalidate_graph(&client, &tx.fresh()));
                Some(AppEvent::SceneRenamed { uuid, old, new })
            }
            ObsEvent::InputsChanged | ObsEvent::SceneItemsChanged | ObsEvent::SceneListChanged => {
                if let Some(scope) = tx.session_scope() {
                    scope.observe_graph_revision(client.next_observation());
                }
                if dirty.invalidate() {
                    graph_invalidation = Some(invalidate_graph(&client, &tx.fresh()));
                    Some(AppEvent::WorkspaceInvalidated)
                } else {
                    None
                }
            }
            ObsEvent::CurrentSceneCollectionChanged(_) => {
                tx.advance_collection();
                dirty.invalidate();
                Some(AppEvent::WorkspaceScopeChanging)
            }
            ObsEvent::CurrentProfileChanged(_)
            | ObsEvent::ProfileListChanged(_)
            | ObsEvent::SceneCollectionListChanged(_) => {
                dirty.invalidate();
                None
            }
            ObsEvent::Ignored => None,
        };
        for publication in graph_invalidation.into_iter().chain(publication) {
            if !enqueue_transport_publication(&pending, &client, &tx, publication) {
                break;
            }
        }
        if client.retirement_reason().is_some() {
            break;
        }
    }
    tx.terminal_reason(ended_because(&client));
    client.retire();
}

fn observation(client: &ObsClient, event: AppEvent) -> AppEvent {
    AppEvent::Observation {
        revision: client.next_observation(),
        event: Box::new(event),
    }
}

/// Publish the scope change, graph invalidation and resynchronization that
/// follow a replaced event subscription. False when the UI queue is full.
fn resynchronize(
    client: &ObsClient,
    tx: &EventSender,
    pending: &tokio::sync::mpsc::Sender<(EventSender, AppEvent)>,
    dirty: &RefreshInvalidation,
) -> bool {
    tx.advance_collection();
    let fresh = tx.fresh();
    let invalidation = invalidate_graph(client, &fresh);
    let queued = [
        AppEvent::WorkspaceScopeChanging,
        invalidation,
        AppEvent::EventsResynchronized,
    ]
    .into_iter()
    .all(|event| enqueue_transport_publication(pending, client, &fresh, event));
    if queued {
        dirty.invalidate();
    }
    queued
}

fn remember_closed(tx: &EventSender, error: Option<AppError>) {
    if let Some(error) = error {
        tx.terminal_reason(user_message(&error));
    }
}

fn ended_because(client: &ObsClient) -> String {
    client
        .retirement_reason()
        .map(retirement_message)
        .unwrap_or_else(|| fl!(LANGUAGE_LOADER, "controller-event-connection-ended"))
}

#[cfg(test)]
mod event_loop_tests;

#[cfg(test)]
mod graph_scan_tests;

#[cfg(test)]
mod ingress_tests;

#[cfg(test)]
mod snapshot_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn invalidations_during_a_scan_coalesce_without_a_third_spurious_wake() {
        let dirty = RefreshInvalidation::default();
        let mut revisions = dirty.revision.subscribe();
        let _ = *revisions.borrow_and_update();
        for _ in 0..256 {
            dirty.invalidate();
        }
        revisions.changed().await.unwrap();
        assert_eq!(*revisions.borrow_and_update(), 256);
        assert!(
            !revisions.has_changed().unwrap(),
            "follow-up scan consumed the whole burst"
        );
        dirty.invalidate();
        revisions.changed().await.unwrap();
        assert_eq!(*revisions.borrow_and_update(), 257);
    }

    #[tokio::test]
    async fn unusable_audio_filter_fails_collection_readback_without_querying_obs() {
        let obs = crate::obs::testing::scripted::ScriptedObs::by_type([]);
        let requests = obs.counts();
        let (client, server) = obs.connect().await;
        let (tx, rx) = std::sync::mpsc::sync_channel(8);

        refresh_after_collection_change(
            Ok(()),
            &client,
            &EventSender::new(tx),
            Err(AppError::storage(crate::infra::error::StorageError::io(
                crate::infra::error::StoreFile::Config,
                std::io::Error::other("config.json is corrupt"),
            ))),
        )
        .await;

        assert!(matches!(
            rx.try_recv(),
            Ok(AppEvent::CommandFailed {
                operation: FailedOperation::CollectionReadback,
                error: AppError::Storage(_),
            })
        ));
        assert!(rx.try_recv().is_err(), "the failure is the only event");
        assert_eq!(
            requests.snapshot().keys().collect::<Vec<_>>(),
            ["GetVersion"],
            "no readback request reaches OBS"
        );
        server.finish().await;
    }
}

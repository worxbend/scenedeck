//! Application controller — routes commands into connection-owned tasks.
//!
//! GTK owns this controller; Tokio owns protocol work. The shared client slot
//! is installed and cleared only by its session generation. SessionScope owns
//! command cancellation, and EventSender fences both session and collection
//! identity before GTK applies a publication. No mutex guard crosses an await.

use crate::fl;
use std::future::Future;
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex};
use tokio::runtime::Handle;

use crate::controller::command::AppCommand;
use crate::controller::dependencies::ControllerDependencies;
use crate::controller::event::{AppEvent, FailedOperation};
use crate::controller::event_sender::EventSender;
use crate::controller::lifecycle::SessionScope;
use crate::controller::output_controller::{refresh_output_statuses, OutputController};
use crate::controller::refresh_controller::{
    publish_profiles_after, refresh_after_collection_change, refresh_live_data, refresh_obs_stats,
    refresh_profile_and_collection_lists, BitrateSample,
};
use crate::controller::runtime::single_flight::{Admission, SingleFlight};
use crate::controller::session_controller::SessionController;
use crate::domain::audio::command::AudioCommand;
use crate::domain::audio::mixer::MixerAudioRequest;
use crate::domain::connection::credential::CredentialStore;
use crate::domain::connection::obs_lists::{CollectionName, ProfileName};
use crate::domain::control::ControlAction;
use crate::domain::program::command::ProgramCommand;
use crate::infra::error::{AppError, StorageError, StoreFile};
use crate::infra::i18n::LANGUAGE_LOADER;
use crate::obs::client::ObsClient;
use crate::obs::SceneAudioFilter;
use crate::presentation::error::user_message;

pub struct AppController {
    event_tx: EventSender,
    runtime: Handle,
    dependencies: ControllerDependencies,
    /// Shared slot written by the session task once connected, read by
    /// per-command tasks.  `None` while disconnected.
    client_slot: Arc<Mutex<Option<ObsClient>>>,
    outputs: OutputController,
    session: SessionController,
    bitrate_sample: BitrateSample,
    workspace: super::workspace::WorkspaceController,
    thumbnails: super::thumbnails::ThumbnailController,
    mixer_queue: SingleFlight<(MixerAudioRequest, EventSender)>,
    refresh_queue: SingleFlight<()>,
    refresh_task: Option<tokio::task::JoinHandle<()>>,
}

impl AppController {
    pub fn new(runtime: Handle, event_tx: SyncSender<AppEvent>) -> Self {
        Self::with_dependencies(runtime, event_tx, ControllerDependencies::default())
    }

    pub fn with_dependencies(
        runtime: Handle,
        event_tx: SyncSender<AppEvent>,
        dependencies: ControllerDependencies,
    ) -> Self {
        let client_slot = Arc::new(Mutex::new(None));
        let bitrate_sample = Arc::new(Mutex::new(None));
        let scope = SessionScope::initial(client_slot.clone());
        let mut outputs =
            OutputController::new(runtime.clone(), event_tx.clone(), Arc::clone(&client_slot));
        outputs.set_scope(scope.clone());
        let session = SessionController::new(
            runtime.clone(),
            EventSender::new(event_tx.clone()),
            dependencies.clone(),
            scope.clone(),
            Arc::clone(&bitrate_sample),
        );
        let mut workspace = super::workspace::WorkspaceController::new(
            runtime.clone(),
            event_tx.clone(),
            Arc::clone(&client_slot),
        );
        workspace.set_scope(scope);
        let thumbnails = super::thumbnails::ThumbnailController::new(
            runtime.clone(),
            event_tx.clone(),
            client_slot.clone(),
        );
        Self {
            thumbnails,
            mixer_queue: SingleFlight::new(),
            refresh_queue: SingleFlight::new(),
            refresh_task: None,
            event_tx: EventSender::new(event_tx),
            runtime,
            dependencies,
            client_slot,
            outputs,
            session,
            bitrate_sample,
            workspace,
        }
    }

    /// The credential store Connect reads, shared with the Settings editor.
    pub(crate) fn credentials(&self) -> Arc<dyn CredentialStore> {
        self.dependencies.credentials()
    }

    pub fn handle(&mut self, cmd: AppCommand) {
        match cmd {
            AppCommand::ApplyAudioPreset(plan) => self.workspace.preset(plan),
            AppCommand::CancelAudioPreset => self.workspace.cancel_preset(),
            AppCommand::CaptureThumbnail(request) => self.thumbnails.request(request),
            AppCommand::CancelThumbnails => self.thumbnails.cancel(),
            AppCommand::ReadWorkspace(request) => self.workspace.request(request, None, None),
            AppCommand::WorkspaceAction {
                request,
                action,
                expected_text,
            } => self.workspace.request(request, Some(action), expected_text),
            AppCommand::CancelWorkspace => self.workspace.cancel(),
            AppCommand::RefreshWorkspaceMedia(request) => self.workspace.media(request),
            AppCommand::Connect => {
                self.thumbnails.cancel();
                self.workspace.cancel();
                if let Some(client) = self.connected_client() {
                    client.retire();
                }
                self.session.connect();
                self.sync_session_scope();
            }
            AppCommand::Disconnect => {
                self.thumbnails.cancel();
                self.workspace.cancel();
                self.session.disconnect(&self.outputs);
                self.sync_session_scope();
            }

            AppCommand::SwitchPrimaryScene(id) => {
                let admission = self.spawn_with_client(|c, tx| async move {
                    let action = ControlAction::from(ProgramCommand::SetProgram(id));
                    let result = c
                        .execute_control_if(&action, &|| tx.accepts_current_scope())
                        .await;
                    report_err(result, &tx).await;
                    // OBS emits CurrentProgramSceneChanged via the event loop;
                    // no manual refresh needed.
                });
                if let Err(error) = admission {
                    tracing::warn!(%error, "scene switch ignored");
                }
            }

            AppCommand::SetCurrentProfile(name) => self.select_profile(name),
            AppCommand::SetCurrentSceneCollection(name) => self.select_scene_collection(name),

            AppCommand::SetInputMute {
                scope,
                input,
                muted,
            } => {
                self.workspace
                    .audio(scope, AudioCommand::Mute { input, muted });
            }

            AppCommand::SetInputVolume {
                scope,
                input,
                volume_mul,
            } => {
                let db = if volume_mul > 0.0 {
                    20.0 * volume_mul.log10()
                } else {
                    -100.0
                };
                self.workspace.audio(
                    scope,
                    AudioCommand::Volume {
                        input,
                        db: crate::domain::audio::gain::VolumeDb::clamped(db),
                    },
                );
            }
            AppCommand::RefreshMixerSceneAudio(scene) => self.refresh_mixer_scene_audio(scene),

            AppCommand::SetOutput { kind, active } => self.outputs.set_output(kind, active),
            AppCommand::RefreshStats => self.refresh_stats(),

            AppCommand::RefreshData => self.refresh_data(),
        }
    }

    // ── Private ───────────────────────────────────────────────────────────────

    fn refresh_data(&mut self) {
        let Admission::Started(mut jobs) = self.refresh_queue.offer(()) else {
            return;
        };
        let dependencies = self.dependencies.clone();
        let client = self.connected_client();
        let scope = self.session.scope();
        let tx = self.event_tx.scoped(&scope);
        // This is one controller-owned worker, not optional command admission.
        // Even a disconnected/retired scope must finish Doctor's loading state.
        let worker_scope = scope.clone();
        let worker_tx = tx.clone();
        let worker = async move {
            let (scope, tx) = (worker_scope, worker_tx);
            while jobs.next().is_some() {
                let Some(client) = client.as_ref().filter(|_| scope.is_active()) else {
                    // End the worker before answering, so a request that
                    // arrives during the send starts a new one.
                    drop(jobs);
                    reject_graph_refresh(&tx, not_connected()).await;
                    return;
                };
                let scan = async {
                    let config = match load_config_blocking(dependencies.clone()).await {
                        Ok(config) => config,
                        Err(error) => return reject_graph_refresh(&tx, error).await,
                    };
                    let tx = tx.fresh();
                    refresh_profile_and_collection_lists(client, &tx).await;
                    refresh_output_statuses(client, &tx)
                        .await
                        .publish(&tx)
                        .await;
                    refresh_live_data(client, &tx, &config.live.audio_inputs).await;
                };
                tokio::select! {
                    biased;
                    () = scope.cancelled() => {
                        drop(jobs);
                        reject_graph_refresh(&tx, not_connected()).await;
                        return;
                    },
                    () = scan => {}
                }
            }
        };
        // A reserved single worker is retained by the session until after
        // disconnect drainage. Scope retirement then cancels and joins it.
        // Spawning is the only activity check, so a scope that retires between
        // a check and the spawn cannot strand the queue.
        self.refresh_task = scope.spawn_reserved(&self.runtime, worker).or_else(|| {
            // No request can be admitted here; still finish Doctor's loading.
            Some(
                self.runtime
                    .spawn(async move { reject_graph_refresh(&tx, not_connected()).await }),
            )
        });
    }

    fn select_profile(&self, name: ProfileName) {
        let admission = self.spawn_with_client(|c, tx| async move {
            let result = c.set_current_profile(&name).await;
            publish_profiles_after(result, &c, &tx).await;
        });
        self.publish_refused(admission, FailedOperation::Profile);
    }

    fn select_scene_collection(&mut self, name: CollectionName) {
        let dependencies = self.dependencies.clone();
        let admission = self.spawn_with_client(|c, tx| async move {
            let result = c.set_current_scene_collection(&name).await;
            let audio_filter = load_config_blocking(dependencies)
                .await
                .map(|config| config.live.audio_inputs);
            refresh_after_collection_change(result, &c, &tx, audio_filter).await;
        });
        // A refused spawn leaves the collection where it is, so work that
        // belonged to that collection stays admitted.
        if admission.is_ok() {
            self.thumbnails.cancel();
            self.workspace.cancel_preset();
            self.workspace.cancel();
        }
        self.publish_refused(admission, FailedOperation::Collection);
    }

    /// The operator picked this profile or collection in the sidebar; a
    /// refused selection must say why instead of doing nothing.
    fn publish_refused(&self, admission: Result<(), AppError>, operation: FailedOperation) {
        if let Err(error) = admission {
            self.event_tx
                .publish_refusal(&self.runtime, AppEvent::CommandFailed { operation, error });
        }
    }

    fn refresh_stats(&self) {
        let bitrate_sample = Arc::clone(&self.bitrate_sample);
        // A best-effort sample on page open. The session's own poll keeps the
        // stats current and warns when they stop, so neither a refusal nor a
        // failed read here is worth a warning.
        let admission = self.spawn_with_client(|c, tx| async move {
            if let Err(error) = refresh_obs_stats(&c, &tx, &bitrate_sample).await {
                tracing::debug!(%error, "stats sample failed");
            }
        });
        if let Err(error) = admission {
            tracing::debug!(%error, "stats sample skipped");
        }
    }

    fn refresh_mixer_scene_audio(&self, request: MixerAudioRequest) {
        let scope = self.session.scope();
        let job = (request, self.event_tx.scoped(&scope));
        let Admission::Started(mut jobs) = self.mixer_queue.offer(job) else {
            return;
        };
        let dependencies = self.dependencies.clone();
        let client = self.connected_client();
        let worker = async move {
            while let Some((request, tx)) = jobs.next() {
                let Some(client) = &client else {
                    let _ = tx
                        .send(AppEvent::MixerAudioInputsFailed {
                            request,
                            message: fl!(LANGUAGE_LOADER, "controller-not-connected"),
                        })
                        .await;
                    continue;
                };
                let config = load_config_blocking(dependencies.clone()).await;
                let revision = client.next_observation();
                let inputs = match config {
                    Ok(config) => {
                        let filter = SceneAudioFilter::new(&config.live.audio_inputs);
                        client
                            .get_scene_audio_inputs(request.scene(), &filter)
                            .await
                    }
                    Err(error) => Err(error),
                };
                match inputs {
                    Ok(inputs) => {
                        let _ = tx
                            .send(AppEvent::Observation {
                                revision,
                                event: Box::new(AppEvent::MixerAudioInputsUpdated {
                                    request,
                                    inputs,
                                }),
                            })
                            .await;
                    }
                    Err(error) => {
                        let _ = tx
                            .send(AppEvent::MixerAudioInputsFailed {
                                request,
                                message: user_message(&error),
                            })
                            .await;
                    }
                }
            }
        };
        if scope.spawn_reserved(&self.runtime, worker).is_none() {
            self.fail_refused_mixer_request();
        }
    }

    /// The Mixer set its loading state before dispatch; a refused worker must
    /// still answer that request.
    fn fail_refused_mixer_request(&self) {
        let Some((request, _)) = self.mixer_queue.take_pending() else {
            return;
        };
        self.event_tx.publish_refusal(
            &self.runtime,
            AppEvent::MixerAudioInputsFailed {
                request,
                message: fl!(LANGUAGE_LOADER, "controller-not-connected"),
            },
        );
    }

    fn sync_session_scope(&mut self) {
        // Active refresh workers belong to their SessionScope. Disconnect must
        // retain admitted reads until drainage, not abort them while rebinding
        // controller queues. Connect already retires the old scope first.
        self.refresh_task.take();
        self.refresh_queue = SingleFlight::new();
        self.mixer_queue = SingleFlight::new();
        let scope = self.session.scope();
        self.outputs.set_scope(scope.clone());
        self.workspace.set_scope(scope);
    }

    pub(crate) fn accepts_scope(&self, generation: u64, collection: Option<u64>) -> bool {
        let scope = self.session.scope();
        scope.owns_generation(generation)
            && collection.is_none_or(|epoch| scope.is_active() && scope.collection() == epoch)
    }

    pub(crate) fn shutdown(&mut self) -> tokio::task::JoinHandle<()> {
        if let Some(task) = self.refresh_task.take() {
            task.abort();
        }
        self.thumbnails.cancel();
        self.workspace.cancel();
        if let Some(client) = self.connected_client() {
            client.retire();
        }
        self.session.shutdown()
    }

    /// The live OBS client, if a session is currently connected.
    ///
    /// The lock is taken and released here; the returned client is a cheap
    /// handle, so nothing holds the mutex across an await.
    fn connected_client(&self) -> Option<ObsClient> {
        crate::infra::sync::lock_or_recover(self.client_slot.as_ref()).clone()
    }

    /// Run `f` against the connected client and spawn the future it builds.
    ///
    /// `f` itself runs here on the GTK thread and only builds the future; the
    /// future is what crosses to the Tokio runtime, which is why `Send` is
    /// required of `Fut` and not of `f`. A command is refused, and the
    /// refusal returned, while disconnected or at the session's command
    /// capacity; the caller decides whether the operator hears about it.
    fn spawn_with_client<F, Fut>(&self, f: F) -> Result<(), AppError>
    where
        F: FnOnce(ObsClient, EventSender) -> Fut,
        Fut: Future<Output = ()> + Send + 'static,
    {
        let client = self.connected_client().ok_or_else(not_connected)?;
        let scope = self.session.scope();
        match scope.spawn(&self.runtime, f(client, self.event_tx.scoped(&scope))) {
            Some(_task) => Ok(()),
            // A scope that still holds a client but no longer admits work is
            // being retired: for the operator that is a lost connection.
            None if scope.is_active() => Err(command_capacity_full()),
            None => Err(not_connected()),
        }
    }
}

/// Seams for controller tests outside this module.
#[cfg(test)]
impl AppController {
    /// A controller whose session runs `runner` instead of connecting to OBS.
    pub(super) fn with_session_runner(
        runtime: Handle,
        event_tx: SyncSender<AppEvent>,
        dependencies: ControllerDependencies,
        runner: Arc<dyn crate::controller::session_controller::SessionRunner>,
    ) -> Self {
        let mut controller =
            Self::with_dependencies(runtime.clone(), event_tx.clone(), dependencies);
        controller.session = SessionController::with_runner(
            runtime,
            EventSender::new(event_tx),
            runner,
            SessionScope::initial(Arc::clone(&controller.client_slot)),
            Arc::clone(&controller.bitrate_sample),
        );
        controller.sync_session_scope();
        controller
    }

    pub(super) fn session_scope(&self) -> SessionScope {
        self.session.scope()
    }

    /// The retained Doctor refresh worker, leaving none behind.
    pub(super) fn take_refresh_task(&mut self) -> Option<tokio::task::JoinHandle<()>> {
        self.refresh_task.take()
    }
}

impl Drop for AppController {
    fn drop(&mut self) {
        if let Some(task) = self.refresh_task.take() {
            task.abort();
        }
    }
}

/// Forward a failed OBS call to the UI as an error event.
///
/// Generic over the success type on purpose: some of these calls return a
/// value the caller does not need (`toggle_input_mute` reports the resulting
/// mute state), and a `Result<(), _>` signature would not accept them.
async fn report_err<T>(result: Result<T, AppError>, tx: &EventSender) {
    if let Err(error) = result {
        let _ = tx
            .send(AppEvent::CommandFailed {
                operation: FailedOperation::Command,
                error,
            })
            .await;
    }
}

async fn reject_graph_refresh(tx: &EventSender, error: AppError) {
    // A refused send means GTK already moved to a newer session, whose own
    // lifecycle event ends Doctor's loading state.
    let _ = tx.send(AppEvent::GraphRefreshRejected(error)).await;
}

fn not_connected() -> AppError {
    AppError::Connection(fl!(LANGUAGE_LOADER, "controller-not-connected"))
}

fn command_capacity_full() -> AppError {
    AppError::Request(fl!(LANGUAGE_LOADER, "controller-command-capacity-full"))
}

/// The stored config, read on the blocking pool. A failed read or a crashed
/// storage worker is an error, never a silent default: defaults would apply
/// the wrong audio filter without telling anyone.
async fn load_config_blocking(
    dependencies: ControllerDependencies,
) -> Result<crate::storage::config::AppConfig, AppError> {
    tokio::task::spawn_blocking(move || dependencies.load_config())
        .await
        .map_err(|error| AppError::storage(StorageError::worker(StoreFile::Config, error)))?
}

#[cfg(test)]
mod tests;

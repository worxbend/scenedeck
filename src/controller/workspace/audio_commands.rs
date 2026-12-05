//! Audio commands for the operating workspace.
//!
//! Each input audio setting has its own single-worker queue, so the writes
//! for one setting reach OBS one at a time and in send order, and a newer
//! command replaces one still waiting. Different settings never replace each
//! other: a volume change cannot drop a queued mute. At most
//! [`AUDIO_TASK_CAPACITY`] workers run at once, and a worker holds its place
//! until its task ends, whether or not its command was cancelled.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use tokio::task::JoinHandle;

use super::{bounded_workspace_read, validate_scope};
use crate::controller::event::AppEvent;
use crate::controller::event_sender::EventSender;
use crate::controller::lifecycle::{AdmissionRefused, OperationKind, OperationLease};
use crate::controller::runtime::budgets::AUDIO_TASK_CAPACITY;
use crate::controller::runtime::single_flight::{Admission, SingleFlight, Worker};
use crate::domain::audio::command::{AudioCommand, InputAudioSetting};
use crate::domain::control::ControlAction;
use crate::domain::kernel::scope::ProductionScope;
use crate::obs::client::ObsClient;

/// One audio command and the context it was sent in.
pub(super) struct AudioJob {
    pub(super) command: AudioCommand,
    pub(super) scope: ProductionScope,
    /// The controller's cancellation count when the command was sent.
    pub(super) ticket: u64,
    /// Bound to the session and collection current when the command was
    /// sent, so a command waiting behind an older one is judged on its own.
    pub(super) tx: EventSender,
}

/// The commands of one input audio setting and the task draining them.
struct SettingQueue {
    jobs: SingleFlight<AudioJob>,
    worker: Option<JoinHandle<()>>,
}

impl SettingQueue {
    fn idle() -> Self {
        Self {
            jobs: SingleFlight::new(),
            worker: None,
        }
    }

    fn is_running(&self) -> bool {
        self.worker.as_ref().is_some_and(|task| !task.is_finished())
    }
}

/// The per-setting queues and the cap on their running workers.
#[derive(Default)]
pub(super) struct AudioCommandQueue {
    settings: HashMap<InputAudioSetting, SettingQueue>,
}

impl AudioCommandQueue {
    /// Queues `job` behind the command its setting is running, in place of
    /// one still waiting there. An idle setting gets a worker from `spawn`
    /// while the cap has room; past the cap the command is dropped with a
    /// warning, not queued.
    pub(super) fn offer(
        &mut self,
        job: AudioJob,
        spawn: impl FnOnce(Worker<AudioJob>) -> Option<JoinHandle<()>>,
    ) {
        self.settings.retain(|_, queue| queue.is_running());
        let setting = job.command.input_setting();
        let others = self
            .settings
            .keys()
            .filter(|running| **running != setting)
            .count();
        let queue = self
            .settings
            .entry(setting)
            .or_insert_with(SettingQueue::idle);
        let Admission::Started(worker) = queue.jobs.offer(job) else {
            return;
        };
        if others >= AUDIO_TASK_CAPACITY {
            tracing::warn!("audio command admission full");
            drop(worker);
            queue.jobs.discard_pending();
            return;
        }
        match spawn(worker) {
            Some(task) => queue.worker = Some(task),
            // The refused task dropped its worker; the job goes with it.
            None => queue.jobs.discard_pending(),
        }
    }

    /// Drops every command still waiting. Each running worker keeps the
    /// command it holds, and its place under the cap, until its task ends.
    pub(super) fn discard_pending(&self) {
        for queue in self.settings.values() {
            queue.jobs.discard_pending();
        }
    }
}

/// What every command one worker drains shares.
pub(super) struct AudioWorker {
    pub(super) client: ObsClient,
    pub(super) cancellation: Arc<AtomicU64>,
}

impl AudioWorker {
    /// Runs the setting's commands one after another until none is waiting.
    pub(super) async fn drain(self, mut jobs: Worker<AudioJob>) {
        while let Some(job) = jobs.next() {
            self.run(job).await;
        }
    }

    async fn run(&self, job: AudioJob) {
        let AudioJob {
            command,
            scope,
            ticket,
            tx,
        } = job;
        let Some(evidence) = self.admit(&tx) else {
            return;
        };
        let action = ControlAction::Audio(command);
        let is_current =
            || self.cancellation.load(Ordering::Acquire) == ticket && tx.accepts_current_scope();
        let write = async {
            validate_scope(&self.client, &scope).await?;
            if !is_current() {
                return Ok(());
            }
            self.client
                .execute_control_if(&action, &|| {
                    let valid = is_current();
                    if valid {
                        evidence.dispatch();
                    }
                    valid
                })
                .await
                .map_err(|error| crate::presentation::error::user_message(&error))
        };
        let result = bounded_workspace_read(&self.client, write).await;
        if result.is_ok() {
            evidence.acknowledge();
        }
        evidence.finish(result.clone());
        if let Err(error) = result {
            if self.cancellation.load(Ordering::Acquire) == ticket {
                // Refused only once the scope went stale or GTK stopped
                // listening; either way nobody waits for this failure.
                let _ = tx.send(AppEvent::WorkspaceAudioFailed(error)).await;
            }
        }
    }

    /// Journals one command, or `None` when the session refuses it. Like a
    /// full cap, a full journal drops the command with a warning instead of
    /// reporting it to the operator.
    fn admit(&self, tx: &EventSender) -> Option<OperationLease> {
        match tx.operation(OperationKind::Audio, self.client.endpoint().into()) {
            Ok(evidence) => Some(evidence),
            Err(AdmissionRefused::JournalFull) => {
                tracing::warn!("audio command admission refused (journal full)");
                None
            }
            Err(AdmissionRefused::Inactive) => None,
        }
    }
}

#[cfg(test)]
mod tests;

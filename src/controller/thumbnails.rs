//! Independent bounded scene stills. A single task never blocks workspace mutations.
use crate::{
    controller::{event::AppEvent, runtime::budgets::THUMBNAIL_BUDGET},
    domain::{kernel::scope::ProductionScope, workspace::request::ThumbnailRequest},
    obs::client::ObsClient,
};
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    mpsc::{SyncSender, TrySendError},
    Arc, Mutex,
};
use tokio::{runtime::Handle, task::JoinHandle};

/// Puts capture completions on the bounded GTK event queue.
///
/// Stills are lossy by design: a completion never waits for queue capacity,
/// so control results keep their place. One that finds the queue full is
/// dropped, counted and logged; `ui::previews` recovers by expiring the
/// pending request and asking again.
#[derive(Clone)]
struct CompletionPublisher {
    tx: SyncSender<AppEvent>,
    dropped: Arc<AtomicU64>,
}
impl CompletionPublisher {
    fn publish(&self, request: ThumbnailRequest, result: Result<Vec<u8>, String>) {
        match self
            .tx
            .try_send(AppEvent::ThumbnailLoaded { request, result })
        {
            Ok(()) => {}
            Err(TrySendError::Full(_)) => {
                let dropped = self.dropped.fetch_add(1, Ordering::Relaxed) + 1;
                tracing::debug!(
                    dropped,
                    "thumbnail completion dropped: GTK event queue is full"
                );
            }
            // GTK dropped the receiver at shutdown; nobody is left to show the still.
            Err(TrySendError::Disconnected(_)) => {
                tracing::debug!("thumbnail completion dropped: GTK event queue is closed");
            }
        }
    }
}

pub(crate) struct ThumbnailController {
    runtime: Handle,
    publisher: CompletionPublisher,
    slot: Arc<Mutex<Option<ObsClient>>>,
    task: Option<JoinHandle<()>>,
    cancelled: Arc<AtomicBool>,
    worker_client: Option<ObsClient>,
}
impl ThumbnailController {
    pub(crate) fn new(
        runtime: Handle,
        tx: SyncSender<AppEvent>,
        slot: Arc<Mutex<Option<ObsClient>>>,
    ) -> Self {
        Self {
            runtime,
            publisher: CompletionPublisher {
                tx,
                dropped: Arc::new(AtomicU64::new(0)),
            },
            slot,
            task: None,
            cancelled: Arc::new(AtomicBool::new(false)),
            worker_client: None,
        }
    }
    pub(crate) fn cancel(&mut self) {
        // obws retains unanswered request IDs even when their futures are dropped.
        self.cancelled.store(true, Ordering::Relaxed);
    }
    pub(crate) fn request(&mut self, request: ThumbnailRequest) {
        let client = crate::infra::sync::lock_or_recover(self.slot.as_ref()).clone();
        if self.task.as_ref().is_some_and(|task| !task.is_finished()) {
            if self
                .worker_client
                .as_ref()
                .zip(client.as_ref())
                .is_some_and(|(old, current)| old.same_connection(current))
            {
                self.publisher.publish(
                    request,
                    Err("A previous thumbnail is still awaiting OBS".into()),
                );
                return;
            }
            // The retired receiver list belongs to another socket, never the active controls.
            self.cancel();
            if let Some(task) = self.task.take() {
                task.abort();
            }
        }
        self.worker_client = client.clone();
        let publisher = self.publisher.clone();
        self.cancelled = Arc::new(AtomicBool::new(false));
        let cancelled = self.cancelled.clone();
        self.task = Some(self.runtime.spawn(async move {
            let capture = async {
                if cancelled.load(Ordering::Relaxed) {
                    return Err("Thumbnail cancelled".into());
                }
                let client = client.ok_or_else(|| "OBS is disconnected".to_string())?;
                if client.endpoint() != request.scope.endpoint {
                    return Err("Thumbnail endpoint changed".to_string());
                }
                check_collection(&client, &request.scope).await?;
                if cancelled.load(Ordering::Relaxed) {
                    return Err("Thumbnail cancelled".into());
                }
                let image = client
                    .get_scene_thumbnail(&request.scene, &cancelled)
                    .await
                    .map_err(|error| crate::presentation::error::user_message(&error))?;
                if cancelled.load(Ordering::Relaxed) {
                    return Err("Thumbnail cancelled".into());
                }
                check_collection(&client, &request.scope).await?;
                Ok(image)
            };
            tokio::pin!(capture);
            tokio::select! {
                result = &mut capture => {
                    if !cancelled.load(Ordering::Relaxed) {
                        publisher.publish(request.clone(), result);
                    }
                }
                _ = tokio::time::sleep(THUMBNAIL_BUDGET) => {
                    // Drain this receiver. An Ok still stays uncancelled so the card can take it.
                    let result = capture.await;
                    let publish = (result.is_ok() && !cancelled.load(Ordering::Relaxed))
                        || (result.is_err() && !cancelled.swap(true, Ordering::Relaxed));
                    if publish {
                        publisher.publish(request.clone(), result);
                    }
                }
            }
        }));
    }
}
impl Drop for ThumbnailController {
    fn drop(&mut self) {
        self.cancel();
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }
}

async fn check_collection(client: &ObsClient, scope: &ProductionScope) -> Result<(), String> {
    let collection = client
        .get_thumbnail_collection()
        .await
        .map_err(|error| crate::presentation::error::user_message(&error))?;
    if collection != scope.collection {
        return Err("Thumbnail collection changed".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests;

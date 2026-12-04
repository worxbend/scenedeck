//! Independent bounded scene stills. A single task never blocks workspace mutations.
use crate::{
    controller::{event::AppEvent, runtime::budgets::THUMBNAIL_BUDGET},
    domain::{kernel::scope::ScopeBinding, workspace::request::ThumbnailRequest},
    obs::client::ObsClient,
};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::SyncSender,
    Arc, Mutex,
};
use tokio::{runtime::Handle, task::JoinHandle};

pub(crate) struct ThumbnailController {
    runtime: Handle,
    tx: SyncSender<AppEvent>,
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
            tx,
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
                let _ = self.tx.try_send(AppEvent::ThumbnailLoaded {
                    request,
                    result: Err("A previous thumbnail is still awaiting OBS".into()),
                });
                return;
            }
            // The retired receiver list belongs to another socket, never the active controls.
            self.cancel();
            if let Some(task) = self.task.take() {
                task.abort();
            }
        }
        self.worker_client = client.clone();
        let tx = self.tx.clone();
        self.cancelled = Arc::new(AtomicBool::new(false));
        let cancelled = self.cancelled.clone();
        self.task = Some(self.runtime.spawn(async move {
            let capture = async {
                if cancelled.load(Ordering::Relaxed) { return Err("Thumbnail cancelled".into()); }
                let client = client.ok_or_else(|| "OBS is disconnected".to_string())?;
                if client.endpoint() != request.scope.endpoint {
                    return Err("Thumbnail endpoint changed".to_string());
                }
                check_collection(&client, &request.scope).await?;
                if cancelled.load(Ordering::Relaxed) { return Err("Thumbnail cancelled".into()); }
                let image = client.get_scene_thumbnail(&request.scene, &cancelled).await.map_err(|error| error.to_string())?;
                if cancelled.load(Ordering::Relaxed) { return Err("Thumbnail cancelled".into()); }
                check_collection(&client, &request.scope).await?;
                Ok(image)
            };
            tokio::pin!(capture);
            tokio::select! {
                result = &mut capture => {
                    if !cancelled.load(Ordering::Relaxed) {
                        let _ = tx.try_send(AppEvent::ThumbnailLoaded { request: request.clone(), result });
                    }
                }
                _ = tokio::time::sleep(THUMBNAIL_BUDGET) => {
                    if !cancelled.swap(true, Ordering::Relaxed) {
                        let _ = tx.try_send(AppEvent::ThumbnailLoaded {
                            request: request.clone(), result: Err("Thumbnail timed out".into()),
                        });
                    }
                    // Drain this one transaction; retries must not accumulate obws receivers.
                    let _ = capture.await;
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

async fn check_collection(client: &ObsClient, scope: &ScopeBinding) -> Result<(), String> {
    let collection = client
        .get_thumbnail_collection()
        .await
        .map_err(|error| error.to_string())?;
    if collection != scope.collection {
        return Err("Thumbnail collection changed".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests;

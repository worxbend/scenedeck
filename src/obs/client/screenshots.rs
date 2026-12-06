//! Scene-card thumbnails and explicit source screenshots.

use crate::infra::error::{AppError, ObsRequestError};

use super::super::error::{from_gate, refused};

impl super::ObsClient {
    pub(crate) async fn get_scene_thumbnail(
        &self,
        source: &str,
        cancelled: &std::sync::atomic::AtomicBool,
    ) -> Result<String, AppError> {
        if cancelled.load(std::sync::atomic::Ordering::Relaxed) {
            return Err(refused(ObsRequestError::THUMBNAIL_CANCELLED));
        }
        let settings = self
            .images
            .run(self.inner.config().video_settings())
            .await
            .map_err(|error| from_gate("GetVideoSettings", error))?;
        if cancelled.load(std::sync::atomic::Ordering::Relaxed) {
            return Err(refused(ObsRequestError::THUMBNAIL_CANCELLED));
        }
        let (width, height) =
            super::thumbnail_dimensions(settings.base_width, settings.base_height);
        self.source_screenshot(source, width, height, &self.images)
            .await
    }

    pub(crate) async fn get_thumbnail_collection(&self) -> Result<String, AppError> {
        self.images
            .run(self.inner.scene_collections().list())
            .await
            .map(|collections| collections.current)
            .map_err(|error| from_gate("GetSceneCollectionList", error))
    }
    pub(crate) async fn get_source_screenshot(&self, source: &str) -> Result<String, AppError> {
        self.source_screenshot(source, 960, 540, &self.requests)
            .await
    }
    async fn source_screenshot(
        &self,
        source: &str,
        width: u32,
        height: u32,
        requests: &super::super::requests::RequestGate,
    ) -> Result<String, AppError> {
        requests
            .run(
                self.inner
                    .sources()
                    .take_screenshot(obws::requests::sources::TakeScreenshot {
                        source: obws::requests::sources::SourceId::Name(source),
                        format: "png",
                        width: Some(width),
                        height: Some(height),
                        compression_quality: Some(-1),
                    }),
            )
            .await
            .map_err(|error| from_gate("GetSourceScreenshot", error))
    }
}

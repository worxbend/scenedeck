//! Scene-card thumbnails.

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
        self.capture_png(source, width, height).await
    }

    pub(crate) async fn get_thumbnail_collection(&self) -> Result<String, AppError> {
        self.images
            .run(self.inner.scene_collections().list())
            .await
            .map(|collections| collections.current)
            .map_err(|error| from_gate("GetSceneCollectionList", error))
    }

    async fn capture_png(&self, source: &str, width: u32, height: u32) -> Result<String, AppError> {
        self.images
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

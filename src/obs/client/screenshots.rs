//! Scene-card thumbnails.
//!
//! OBS returns a data-URI PNG. This module checks the bound and returns the
//! bytes, so the UI never decodes a payload.

use base64::Engine as _;

use crate::infra::error::{AppError, ObsRequestError};

use super::super::error::{from_gate, refused, static_cause};

/// Widest still requested from OBS, and the widest PNG accepted back.
pub(super) const MAX_THUMBNAIL_WIDTH: u32 = 384;
/// Tallest still requested from OBS, and the tallest PNG accepted back.
pub(super) const MAX_THUMBNAIL_HEIGHT: u32 = 216;
/// Encoded payload text longer than this is refused before it is decoded.
const MAX_ENCODED_PNG_LEN: usize = 512 * 1024;
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
const DATA_URI_PREFIX: &str = "data:image/png;base64,";

impl super::ObsClient {
    pub(crate) async fn get_scene_thumbnail(
        &self,
        source: &str,
        cancelled: &std::sync::atomic::AtomicBool,
    ) -> Result<Vec<u8>, AppError> {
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

    async fn capture_png(
        &self,
        source: &str,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, AppError> {
        let payload =
            self.images
                .run(self.inner.sources().take_screenshot(
                    obws::requests::sources::TakeScreenshot {
                        source: obws::requests::sources::SourceId::Name(source),
                        format: "png",
                        width: Some(width),
                        height: Some(height),
                        compression_quality: Some(-1),
                    },
                ))
                .await
                .map_err(|error| from_gate("GetSourceScreenshot", error))?;
        decode_bounded_png(&payload).ok_or_else(|| {
            static_cause(
                "GetSourceScreenshot",
                "thumbnail image is not a bounded PNG",
            )
        })
    }
}

/// PNG bytes when `payload` is a bounded data-URI PNG, otherwise nothing.
fn decode_bounded_png(payload: &str) -> Option<Vec<u8>> {
    let encoded = payload.strip_prefix(DATA_URI_PREFIX)?;
    // The cap is on the text OBS sent, so a huge URI never becomes a buffer.
    if encoded.len() > MAX_ENCODED_PNG_LEN {
        return None;
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .ok()?;
    let (width, height) = png_size(&bytes)?;
    (width > 0 && height > 0 && width <= MAX_THUMBNAIL_WIDTH && height <= MAX_THUMBNAIL_HEIGHT)
        .then_some(bytes)
}

fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 24 || &bytes[..8] != PNG_SIGNATURE || &bytes[12..16] != b"IHDR" {
        return None;
    }
    let width = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
    let height = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
    Some((width, height))
}

/// A data URI and the bytes it carries. `width` and `height` are not checked.
#[cfg(test)]
pub(crate) fn png_data_uri(width: u32, height: u32) -> (String, Vec<u8>) {
    let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    bytes.extend(width.to_be_bytes());
    bytes.extend(height.to_be_bytes());
    let uri = format!(
        "{DATA_URI_PREFIX}{}",
        base64::engine::general_purpose::STANDARD.encode(&bytes)
    );
    (uri, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_header_is_checked_before_the_bytes_leave_obs() {
        assert!(decode_bounded_png("data:image/png;base64,aGVsbG8=").is_none());
        assert!(decode_bounded_png("data:image/jpeg;base64,aGVsbG8=").is_none());
        assert!(decode_bounded_png(&format!(
            "{DATA_URI_PREFIX}{}",
            "A".repeat(MAX_ENCODED_PNG_LEN + 1)
        ))
        .is_none());
        let (uri, bytes) = png_data_uri(MAX_THUMBNAIL_WIDTH, MAX_THUMBNAIL_HEIGHT);
        assert_eq!(decode_bounded_png(&uri).as_deref(), Some(bytes.as_slice()));
        let mut wide = bytes;
        wide[16..20].copy_from_slice(&385u32.to_be_bytes());
        let wide_uri = format!(
            "{DATA_URI_PREFIX}{}",
            base64::engine::general_purpose::STANDARD.encode(&wide)
        );
        assert!(decode_bounded_png(&wide_uri).is_none());
        wide[16..20].copy_from_slice(&MAX_THUMBNAIL_WIDTH.to_be_bytes());
        wide[20..24].copy_from_slice(&217u32.to_be_bytes());
        let tall_uri = format!(
            "{DATA_URI_PREFIX}{}",
            base64::engine::general_purpose::STANDARD.encode(&wide)
        );
        assert!(decode_bounded_png(&tall_uri).is_none());
    }
}

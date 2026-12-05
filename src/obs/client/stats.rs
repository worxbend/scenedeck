//! Process counters and stream output health.

use crate::domain::diagnostics::observation::{ObsStats, StreamHealth};
use crate::infra::error::AppError;

use crate::obs::mapper;

use super::super::error::from_gate;

impl super::ObsClient {
    /// OBS process performance counters (`GetStats`) — CPU, memory, FPS,
    /// render/output frame timing. Available regardless of streaming state.
    pub async fn get_obs_stats(&self) -> Result<ObsStats, AppError> {
        let mut stats = self
            .request(self.inner.general().stats())
            .await
            .map(mapper::map_stats)
            .map_err(|error| from_gate("GetStats", error))?;
        match self.request(self.inner.config().video_settings()).await {
            Ok(settings) => stats.configured_fps = mapper::configured_fps(&settings),
            Err(error) => tracing::debug!(%error, "configured video FPS unavailable"),
        }
        Ok(stats)
    }

    /// Stream output health (`GetStreamStatus`) — congestion, dropped frames,
    /// and the cumulative byte counter used to derive a rolling bitrate. OBS
    /// reports zeroed counters while the stream is inactive.
    pub async fn get_stream_health(&self) -> Result<StreamHealth, AppError> {
        self.request(self.inner.streaming().status())
            .await
            .map(mapper::map_stream_health)
            .map_err(|error| from_gate("GetStreamStatus", error))
    }
}

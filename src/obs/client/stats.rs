//! Process counters and stream output health.
//!
//! `GetStats` and `GetStreamStatus` share one wait. Configured FPS comes from
//! `GetVideoSettings` and is reused for 30 seconds. OBS has no event for a
//! video-settings change, so a profile or scene-collection change drops the
//! cache and an edit inside the current profile waits for that window.

use std::sync::Mutex;
use std::time::Duration;

use tokio::time::Instant;

use crate::domain::diagnostics::observation::{ObsStats, StreamHealth};
use crate::infra::error::AppError;
use crate::infra::sync::lock_or_recover;
use crate::obs::mapper;

use super::super::error::from_gate;

/// How long one successful `GetVideoSettings` read may answer later polls.
pub(super) const VIDEO_SETTINGS_TTL: Duration = Duration::from_secs(30);

/// Last configured frame rate read from OBS, shared by every clone of the client.
pub(super) struct VideoSettingsCache {
    state: Mutex<CacheState>,
}

struct CacheState {
    generation: u64,
    fresh_until: Option<Instant>,
    fps: Option<f64>,
}

impl VideoSettingsCache {
    pub(super) fn new() -> Self {
        Self {
            state: Mutex::new(CacheState {
                generation: 0,
                fresh_until: None,
                fps: None,
            }),
        }
    }

    /// `(generation, Some(fps))` when the cached rate is still inside the TTL.
    /// `fps` itself is `None` when OBS reported an unusable ratio.
    fn lookup(&self, now: Instant) -> (u64, Option<Option<f64>>) {
        let state = lock_or_recover(&self.state);
        let fresh = state.fresh_until.is_some_and(|until| now < until);
        (state.generation, fresh.then_some(state.fps))
    }

    /// `false` when a newer generation retired this read before it was stored.
    fn store(&self, generation: u64, fps: Option<f64>, now: Instant) -> bool {
        let mut state = lock_or_recover(&self.state);
        if state.generation != generation {
            return false;
        }
        state.fps = fps;
        state.fresh_until = Some(now + VIDEO_SETTINGS_TTL);
        true
    }

    fn invalidate(&self) {
        let mut state = lock_or_recover(&self.state);
        state.generation = state.generation.wrapping_add(1);
        state.fresh_until = None;
    }
}

impl super::ObsClient {
    /// Drop the cached frame rate. The next stats read asks OBS again.
    pub(in crate::obs) fn invalidate_video_settings(&self) {
        self.video_settings.invalidate();
    }

    /// `GetStats` and `GetStreamStatus` in one wait.
    ///
    /// Either failure is returned on its own. Configured FPS is filled in
    /// only after the counters succeed, so a broken stats read does not also
    /// ask for video settings.
    pub(crate) async fn get_session_stats(
        &self,
    ) -> (Result<ObsStats, AppError>, Result<StreamHealth, AppError>) {
        let general = self.inner.general();
        let streaming = self.inner.streaming();
        let gate = &self.requests;
        let (stats, health) =
            tokio::join!(gate.run(general.stats()), gate.run(streaming.status()),);
        let health = health
            .map(mapper::map_stream_health)
            .map_err(|error| from_gate("GetStreamStatus", error));
        let stats = match stats {
            Ok(raw) => {
                let mut stats = mapper::map_stats(raw);
                stats.configured_fps = self.configured_fps().await;
                Ok(stats)
            }
            Err(error) => Err(from_gate("GetStats", error)),
        };
        (stats, health)
    }

    async fn configured_fps(&self) -> Option<f64> {
        let (generation, cached) = self.video_settings.lookup(Instant::now());
        if let Some(fps) = cached {
            return fps;
        }
        match self.request(self.inner.config().video_settings()).await {
            Ok(settings) => {
                let fps = mapper::configured_fps(&settings);
                self.video_settings
                    .store(generation, fps, Instant::now())
                    .then_some(fps)
                    .flatten()
            }
            Err(error) => {
                // The counters are still valid. Leave the target unknown and
                // try again on the next poll instead of caching the miss.
                tracing::debug!(%error, "configured video FPS unavailable");
                None
            }
        }
    }
}

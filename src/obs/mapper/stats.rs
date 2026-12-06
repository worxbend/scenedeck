//! Process counters, configured frame rate and stream health.

use obws::responses::general::Stats;
use obws::responses::streaming::StreamStatus;

use crate::domain::diagnostics::observation::{ObsStats, StreamHealth};

/// Convert `GetStreamStatus` into the app's stream health snapshot.
///
/// OBS reports congestion as an `f32` in `0.0..=1.0`; it is widened here and
/// clamped so a malformed reading cannot skew a gauge.
pub(in crate::obs) fn map_stream_health(status: StreamStatus) -> StreamHealth {
    StreamHealth {
        active: status.active,
        reconnecting: status.reconnecting,
        congestion: f64::from(status.congestion).clamp(0.0, 1.0),
        skipped_frames: status.skipped_frames,
        total_frames: status.total_frames,
        bytes: status.bytes,
    }
}

/// Read the configured video target without deriving it from jittery measurements.
pub(in crate::obs) fn configured_fps(
    settings: &obws::responses::config::VideoSettings,
) -> Option<f64> {
    (settings.fps_numerator > 0 && settings.fps_denominator > 0)
        .then(|| f64::from(settings.fps_numerator) / f64::from(settings.fps_denominator))
}

/// Convert `GetStats` into the app's normalized OBS performance snapshot.
pub(in crate::obs) fn map_stats(stats: Stats) -> ObsStats {
    ObsStats {
        free_disk_mib: (stats.available_disk_space.is_finite()
            && stats.available_disk_space >= 0.0)
            .then_some(stats.available_disk_space),
        cpu_usage_percent: stats.cpu_usage,
        memory_usage_mb: stats.memory_usage,
        active_fps: stats.active_fps,
        configured_fps: None,
        average_frame_render_time_ms: stats.average_frame_render_time,
        render_skipped_frames: stats.render_skipped_frames,
        render_total_frames: stats.render_total_frames,
        output_skipped_frames: stats.output_skipped_frames,
        output_total_frames: stats.output_total_frames,
    }
}

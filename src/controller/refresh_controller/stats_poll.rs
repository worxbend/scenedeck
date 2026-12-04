//! The session-owned OBS statistics poll: one `GetStats` and stream-health
//! read per second, the rolling bitrate derived from it, and how loudly a
//! failing poll is logged.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::controller::event::AppEvent;
use crate::controller::event_sender::EventSender;
use crate::infra::error::AppError;
use crate::obs::client::ObsClient;

pub(crate) type BitrateSample = Arc<Mutex<Option<(Instant, u64)>>>;

/// Cadence of the session-owned statistics poll. One second matches OBS's own
/// stats dock and keeps the Stats page charts smooth without flooding the
/// WebSocket connection.
pub(crate) const STATS_POLL_INTERVAL: Duration = Duration::from_secs(1);

/// Read OBS statistics and stream health once and publish them. The bitrate
/// is derived against the previous sample, so it is `None` until a second
/// sample lands and whenever the byte counter resets (e.g. the stream just
/// (re)started).
///
/// Returns the `GetStats` failure, so the caller picks how loudly to log it;
/// a failed stream-health read publishes the sample without stream health.
pub(crate) async fn refresh_obs_stats(
    client: &ObsClient,
    tx: &EventSender,
    bitrate_sample: &BitrateSample,
) -> Result<(), AppError> {
    let observed_at = std::time::Instant::now();
    let stats = client.get_obs_stats().await?;

    let stream = match client.get_stream_health().await {
        Ok(health) => Some(health),
        Err(e) => {
            tracing::debug!(%e, "stream status refresh failed");
            None
        }
    };

    let bitrate_kbps =
        stream.and_then(|health| bitrate_kbps_since_last_sample(bitrate_sample, health.bytes));

    // A refused send means the session or collection moved on; the next
    // poll samples the new one.
    let _ = tx
        .send(AppEvent::StatsUpdated {
            observed_at,
            stats,
            bitrate_kbps,
            stream,
        })
        .await;
    Ok(())
}

/// Whether the session's stats poll is failing, so a stats source that stays
/// broken warns once instead of once a second, and its recovery is logged.
#[derive(Default)]
struct StatsPollHealth {
    failing: bool,
}

impl StatsPollHealth {
    fn record(&mut self, outcome: Result<(), AppError>) {
        let was_failing = std::mem::replace(&mut self.failing, outcome.is_err());
        match (outcome, was_failing) {
            (Err(error), false) => tracing::warn!(%error, "obs stats poll failing"),
            (Err(error), true) => tracing::debug!(%error, "obs stats poll still failing"),
            (Ok(()), true) => tracing::info!("obs stats poll recovered"),
            (Ok(()), false) => {}
        }
    }
}

/// Poll OBS statistics for as long as the session lives.
///
/// obs-websocket v5 has no push event for `GetStats` or `GetStreamStatus`, so
/// a live view of FPS and dropped frames has to be polled. This runs inside the
/// session task rather than being driven by the GTK page that displays it, so
/// the status bar and the Stats page history stay current no matter which page
/// is open — and so it stops the moment the session task is aborted.
///
/// Never returns; callers race it against the OBS event loop.
pub(crate) async fn run_stats_poll_loop(
    client: ObsClient,
    tx: EventSender,
    bitrate_sample: BitrateSample,
) {
    let mut ticker = tokio::time::interval(STATS_POLL_INTERVAL);
    // A slow OBS response should not queue up a burst of catch-up polls.
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

    let mut health = StatsPollHealth::default();
    loop {
        ticker.tick().await;
        health.record(refresh_obs_stats(&client, &tx.fresh(), &bitrate_sample).await);
    }
}

/// Compute kbps from the delta against the last (time, bytes) sample, then
/// store `bytes` as the new sample. Returns `None` on the first sample or
/// whenever the counter goes backwards (stream restarted).
fn bitrate_kbps_since_last_sample(bitrate_sample: &BitrateSample, bytes: u64) -> Option<f64> {
    let now = Instant::now();
    let mut sample = crate::infra::sync::lock_or_recover(bitrate_sample.as_ref());
    let previous = *sample;
    *sample = Some((now, bytes));

    let (prev_time, prev_bytes) = previous?;
    if bytes < prev_bytes {
        return None;
    }

    let elapsed_secs = now.duration_since(prev_time).as_secs_f64();
    if elapsed_secs <= 0.0 {
        return None;
    }

    Some((bytes - prev_bytes) as f64 * 8.0 / elapsed_secs / 1000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The level of every event `record` logs.
    fn levels_logged(record: impl FnOnce()) -> Vec<tracing::Level> {
        use tracing_subscriber::layer::{Context, SubscriberExt};

        struct LevelLog(Arc<Mutex<Vec<tracing::Level>>>);

        impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for LevelLog {
            fn on_event(&self, event: &tracing::Event<'_>, _: Context<'_, S>) {
                self.0.lock().unwrap().push(*event.metadata().level());
            }
        }

        let levels = Arc::new(Mutex::new(Vec::new()));
        let subscriber = tracing_subscriber::registry().with(LevelLog(Arc::clone(&levels)));
        tracing::subscriber::with_default(subscriber, record);
        let levels = levels.lock().unwrap().clone();
        levels
    }

    fn failed_poll() -> Result<(), AppError> {
        Err(AppError::Request("GetStats timed out".into()))
    }

    #[test]
    fn five_failed_stats_polls_warn_once() {
        use tracing::Level;
        let mut health = StatsPollHealth::default();

        let levels = levels_logged(|| {
            for _ in 0..5 {
                health.record(failed_poll());
            }
        });

        assert_eq!(
            levels,
            [
                Level::WARN,
                Level::DEBUG,
                Level::DEBUG,
                Level::DEBUG,
                Level::DEBUG
            ]
        );
    }

    #[test]
    fn a_recovered_stats_poll_logs_once_and_a_new_failure_warns_again() {
        use tracing::Level;
        let mut health = StatsPollHealth::default();

        let levels = levels_logged(|| {
            health.record(Ok(()));
            health.record(failed_poll());
            health.record(Ok(()));
            health.record(Ok(()));
            health.record(failed_poll());
        });

        assert_eq!(levels, [Level::WARN, Level::INFO, Level::WARN]);
    }

    #[test]
    fn bitrate_sample_is_none_until_a_second_sample_arrives() {
        let sample: BitrateSample = Arc::new(Mutex::new(None));

        assert_eq!(bitrate_kbps_since_last_sample(&sample, 1_000), None);
        assert_eq!(sample.lock().unwrap().map(|(_, bytes)| bytes), Some(1_000));
    }

    #[test]
    fn bitrate_sample_returns_none_when_byte_counter_goes_backwards() {
        let sample: BitrateSample = Arc::new(Mutex::new(Some((Instant::now(), 5_000))));

        assert_eq!(bitrate_kbps_since_last_sample(&sample, 1_000), None);
        assert_eq!(sample.lock().unwrap().map(|(_, bytes)| bytes), Some(1_000));
    }

    #[test]
    fn bitrate_sample_computes_kbps_from_byte_delta_over_elapsed_time() {
        let previous_time = Instant::now() - Duration::from_secs(1);
        let sample: BitrateSample = Arc::new(Mutex::new(Some((previous_time, 0))));

        // 125_000 bytes/sec == 1_000_000 bits/sec == 1000 kbps.
        let kbps = bitrate_kbps_since_last_sample(&sample, 125_000)
            .expect("expected a bitrate sample after a prior reading");

        assert!(
            (900.0..=1100.0).contains(&kbps),
            "expected ~1000 kbps, got {kbps}"
        );
    }
}

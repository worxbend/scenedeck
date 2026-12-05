//! How healthy one sampled OBS statistic is, judged against fixed thresholds.
//!
//! These judge the reading the Stats page shows. Its dropped-frame ratio is
//! cumulative, the share since the output started, while the network,
//! render and encoder alerts in `diagnostics::health` judge the share skipped
//! between two samples. The two can disagree for a while after a burst even
//! at the same 1% line: the gauge summarizes the session and the alert
//! watches the present, so neither threshold is derived from the other.

/// FPS is healthy at 95% of the configured target and critical below 80%.
const FPS_WARNING_RATIO: f64 = 0.95;
const FPS_CRITICAL_RATIO: f64 = 0.80;
/// Frame render time is a warning past half the frame budget and critical past
/// 80% of it; beyond that OBS starts missing frames outright.
const FRAME_TIME_WARNING_RATIO: f64 = 0.50;
const FRAME_TIME_CRITICAL_RATIO: f64 = 0.80;
/// Cumulative dropped-frame ratios, matching the thresholds streamers act on.
const DROPPED_WARNING_RATIO: f64 = 0.01;
/// The dropped-frame ratio at which a stream is critical.
pub(crate) const DROPPED_CRITICAL_RATIO: f64 = 0.05;
/// Network congestion reported by OBS.
const CONGESTION_WARNING: f64 = 0.30;
const CONGESTION_CRITICAL: f64 = 0.60;

/// How healthy a statistic reading is.
///
/// Not a `DiagnosticSeverity`: a reading can be unknown, and a healthy one
/// is good rather than informational.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HealthSeverity {
    /// No authoritative target or observation is available.
    Unknown,
    /// Within the expected operating range.
    Good,
    /// Worth watching, but not yet failing.
    Warning,
    /// Actively degrading the stream.
    Critical,
}

impl HealthSeverity {
    /// Classify `value` against ascending warning and critical thresholds.
    fn from_thresholds(value: f64, warning: f64, critical: f64) -> Self {
        if value >= critical {
            Self::Critical
        } else if value >= warning {
            Self::Warning
        } else {
            Self::Good
        }
    }
}

fn usable(rate: Option<f64>) -> Option<f64> {
    rate.filter(|rate| rate.is_finite() && *rate > 0.0)
}

/// Milliseconds available to render one frame at `target` FPS.
pub(crate) fn frame_budget_ms(target: Option<f64>) -> Option<f64> {
    usable(target).map(|target| 1_000.0 / target)
}

/// FPS is inverted relative to the other metrics: falling behind is the failure.
pub(crate) fn fps_severity(fps: f64, target: Option<f64>) -> HealthSeverity {
    let Some(target) = usable(target) else {
        return HealthSeverity::Unknown;
    };
    if !fps.is_finite() {
        return HealthSeverity::Unknown;
    }
    if fps < target * FPS_CRITICAL_RATIO {
        HealthSeverity::Critical
    } else if fps < target * FPS_WARNING_RATIO {
        HealthSeverity::Warning
    } else {
        HealthSeverity::Good
    }
}

/// Frame render time measured against the frame budget.
pub(crate) fn frame_time_severity(value_ms: f64, budget_ms: Option<f64>) -> HealthSeverity {
    let Some(budget_ms) = usable(budget_ms) else {
        return HealthSeverity::Unknown;
    };
    if !value_ms.is_finite() {
        return HealthSeverity::Unknown;
    }
    HealthSeverity::from_thresholds(
        value_ms / budget_ms,
        FRAME_TIME_WARNING_RATIO,
        FRAME_TIME_CRITICAL_RATIO,
    )
}

/// A cumulative dropped-frame ratio.
pub(crate) fn dropped_severity(ratio: f64) -> HealthSeverity {
    HealthSeverity::from_thresholds(ratio, DROPPED_WARNING_RATIO, DROPPED_CRITICAL_RATIO)
}

/// Network congestion as OBS reports it, a `0.0..=1.0` fraction.
pub(crate) fn congestion_severity(congestion: f64) -> HealthSeverity {
    HealthSeverity::from_thresholds(congestion, CONGESTION_WARNING, CONGESTION_CRITICAL)
}

/// Output-thread frames skipped in one poll interval: any is a dropped frame.
pub(crate) fn output_skipped_severity(skipped: f64) -> HealthSeverity {
    if skipped > 0.0 {
        HealthSeverity::Critical
    } else {
        HealthSeverity::Good
    }
}

/// Render-thread frames missed in one poll interval: worth watching.
pub(crate) fn render_skipped_severity(missed: f64) -> HealthSeverity {
    if missed > 0.0 {
        HealthSeverity::Warning
    } else {
        HealthSeverity::Good
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn severity_escalates_at_each_threshold() {
        assert_eq!(
            HealthSeverity::from_thresholds(0.1, 0.3, 0.6),
            HealthSeverity::Good
        );
        assert_eq!(
            HealthSeverity::from_thresholds(0.3, 0.3, 0.6),
            HealthSeverity::Warning
        );
        assert_eq!(
            HealthSeverity::from_thresholds(0.9, 0.3, 0.6),
            HealthSeverity::Critical
        );
    }

    #[test]
    fn frame_budget_follows_the_target_frame_rate() {
        assert!((frame_budget_ms(Some(60.0)).unwrap() - 16.666).abs() < 0.01);
        assert!((frame_budget_ms(Some(30.0)).unwrap() - 33.333).abs() < 0.01);
    }

    #[test]
    fn frame_budget_is_unknown_when_the_target_is_unusable() {
        for target in [
            None,
            Some(0.0),
            Some(-30.0),
            Some(f64::NAN),
            Some(f64::INFINITY),
        ] {
            assert_eq!(frame_budget_ms(target), None);
            assert_eq!(fps_severity(30.0, target), HealthSeverity::Unknown);
            assert_eq!(
                frame_time_severity(10.0, frame_budget_ms(target)),
                HealthSeverity::Unknown
            );
        }
    }

    #[test]
    fn fps_severity_escalates_as_the_render_falls_behind_target() {
        assert_eq!(fps_severity(60.0, Some(60.0)), HealthSeverity::Good);
        assert_eq!(fps_severity(58.0, Some(60.0)), HealthSeverity::Good);
        assert_eq!(fps_severity(55.0, Some(60.0)), HealthSeverity::Warning);
        assert_eq!(fps_severity(40.0, Some(60.0)), HealthSeverity::Critical);
    }

    #[test]
    fn fps_severity_is_unknown_without_a_usable_target() {
        assert_eq!(fps_severity(0.0, None), HealthSeverity::Unknown);
        assert_eq!(fps_severity(f64::NAN, Some(60.0)), HealthSeverity::Unknown);
    }

    #[test]
    fn fps_health_follows_the_configured_target_at_common_rates() {
        for target in [30.0, 59.94, 60.0, 120.0, 144.0] {
            for jitter in [-0.01, 0.0, 0.01] {
                assert_eq!(
                    fps_severity(target + jitter, Some(target)),
                    HealthSeverity::Good
                );
            }
            assert_eq!(
                fps_severity(target * 0.90, Some(target)),
                HealthSeverity::Warning
            );
            assert_eq!(
                fps_severity(target * 0.70, Some(target)),
                HealthSeverity::Critical
            );
            assert_eq!(
                fps_severity(target * FPS_WARNING_RATIO, Some(target)),
                HealthSeverity::Good
            );
            assert_eq!(
                fps_severity(target * FPS_CRITICAL_RATIO, Some(target)),
                HealthSeverity::Warning
            );
            assert_eq!(
                frame_time_severity(0.25 * 1000.0 / target, frame_budget_ms(Some(target))),
                HealthSeverity::Good
            );
        }
    }

    #[test]
    fn frame_time_severity_is_measured_against_the_frame_budget() {
        let budget = frame_budget_ms(Some(60.0));

        assert_eq!(frame_time_severity(4.0, budget), HealthSeverity::Good);
        assert_eq!(frame_time_severity(10.0, budget), HealthSeverity::Warning);
        assert_eq!(frame_time_severity(15.0, budget), HealthSeverity::Critical);
    }

    #[test]
    fn dropped_severity_uses_the_one_and_five_percent_thresholds() {
        assert_eq!(dropped_severity(0.0), HealthSeverity::Good);
        assert_eq!(dropped_severity(0.005), HealthSeverity::Good);
        assert_eq!(dropped_severity(0.02), HealthSeverity::Warning);
        assert_eq!(dropped_severity(0.08), HealthSeverity::Critical);
    }

    #[test]
    fn congestion_severity_uses_the_thirty_and_sixty_percent_thresholds() {
        assert_eq!(congestion_severity(0.1), HealthSeverity::Good);
        assert_eq!(congestion_severity(0.3), HealthSeverity::Warning);
        assert_eq!(congestion_severity(0.8), HealthSeverity::Critical);
    }

    #[test]
    fn any_skipped_output_frame_is_critical_and_a_missed_render_frame_a_warning() {
        assert_eq!(output_skipped_severity(0.0), HealthSeverity::Good);
        assert_eq!(output_skipped_severity(1.0), HealthSeverity::Critical);
        assert_eq!(render_skipped_severity(0.0), HealthSeverity::Good);
        assert_eq!(render_skipped_severity(1.0), HealthSeverity::Warning);
    }
}

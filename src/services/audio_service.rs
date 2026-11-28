//! Audio input queries: decibel conversion and slider range sanitizing.

use crate::domain::audio::{self, MAX_VOLUME_DB, MIN_VOLUME_DB};
// Transition shim: removed when the UI migrates off `AudioService`.
pub use super::audio_debounce::{VolumeChangeDebouncer, VOLUME_SLIDER_DEBOUNCE};

pub struct AudioService;

impl AudioService {
    pub fn volume_mul_to_db(mul: f64) -> f64 {
        audio::volume_mul_to_db(mul)
    }

    pub fn volume_db_to_mul(db: f64) -> f64 {
        audio::volume_db_to_mul(db)
    }

    pub fn format_db(db: f64) -> String {
        if db <= MIN_VOLUME_DB || !db.is_finite() {
            "-inf dB".to_string()
        } else if db.abs() < 0.05 {
            "0.0 dB".to_string()
        } else {
            format!("{db:.1} dB")
        }
    }

    pub fn adjust_volume_db(current_db: f64, delta_db: f64) -> f64 {
        let base = if current_db.is_finite() {
            current_db
        } else {
            MIN_VOLUME_DB
        };
        (base + delta_db).clamp(MIN_VOLUME_DB, MAX_VOLUME_DB)
    }

    pub fn min_volume_db() -> f64 {
        MIN_VOLUME_DB
    }

    pub fn max_volume_db() -> f64 {
        MAX_VOLUME_DB
    }

    pub fn max_volume_mul() -> f64 {
        Self::volume_db_to_mul(MAX_VOLUME_DB)
    }

    pub fn sanitize_volume_db(volume_db: f64) -> f64 {
        audio::sanitize_volume_db(volume_db)
    }

    pub fn slider_db_from_mul(volume_mul: f64) -> f64 {
        Self::sanitize_volume_db(Self::volume_mul_to_db(Self::sanitize_volume_mul(
            volume_mul,
        )))
    }

    pub fn sanitize_volume_mul(volume_mul: f64) -> f64 {
        if volume_mul.is_finite() {
            volume_mul.clamp(0.0, Self::max_volume_mul())
        } else {
            0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_db_for_live_controls() {
        assert_eq!(AudioService::format_db(f64::NEG_INFINITY), "-inf dB");
        assert_eq!(AudioService::format_db(-120.0), "-inf dB");
        assert_eq!(AudioService::format_db(0.01), "0.0 dB");
        assert_eq!(AudioService::format_db(-6.24), "-6.2 dB");
    }

    #[test]
    fn converts_db_to_volume_multiplier() {
        assert_eq!(AudioService::volume_db_to_mul(f64::NEG_INFINITY), 0.0);
        assert!((AudioService::volume_db_to_mul(0.0) - 1.0).abs() < 0.0001);
        assert_eq!(AudioService::volume_db_to_mul(6.0), 1.0);
    }

    #[test]
    fn clamps_fine_adjustment_range() {
        assert_eq!(AudioService::adjust_volume_db(-0.2, 1.0), 0.0);
        assert_eq!(AudioService::adjust_volume_db(6.0, 1.0), 0.0);
        assert_eq!(AudioService::adjust_volume_db(-99.8, -1.0), -100.0);
    }

    #[test]
    fn sanitizes_volume_multiplier_for_obs_mixer_range() {
        assert_eq!(AudioService::sanitize_volume_mul(f64::NAN), 0.0);
        assert_eq!(AudioService::sanitize_volume_mul(-0.5), 0.0);
        assert_eq!(AudioService::max_volume_mul(), 1.0);
        assert_eq!(
            AudioService::sanitize_volume_mul(AudioService::max_volume_mul() + 1.0),
            1.0
        );
    }

    #[test]
    fn maps_slider_position_to_obs_decibel_range() {
        assert_eq!(AudioService::sanitize_volume_db(f64::NAN), -100.0);
        assert_eq!(AudioService::sanitize_volume_db(6.0), 0.0);
        assert_eq!(AudioService::sanitize_volume_db(-120.0), -100.0);
        assert_eq!(AudioService::slider_db_from_mul(2.0), 0.0);
        assert_eq!(AudioService::slider_db_from_mul(0.0), -100.0);
    }

    #[test]
    fn volume_mul_to_db_maps_nonsense_to_silence() {
        assert_eq!(AudioService::volume_mul_to_db(f64::NAN), f64::NEG_INFINITY);
        assert_eq!(
            AudioService::volume_mul_to_db(f64::INFINITY),
            f64::NEG_INFINITY
        );
        assert_eq!(AudioService::volume_mul_to_db(0.0), f64::NEG_INFINITY);
    }
}

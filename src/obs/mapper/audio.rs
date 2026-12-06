//! Volume-meter multipliers as decibel readings, and monitor type both ways.

use obws::common::MonitorType;

use crate::domain::audio::gain::{Decibels, LinearGain};
use crate::domain::audio::meter::{ChannelLevel, InputLevels};
use crate::domain::audio::settings::AudioMonitoring;
use crate::domain::kernel::identity::InputName;

/// The monitoring setting OBS reported. An unknown protocol variant is `None`,
/// so the reader can keep the previous off fallback without treating it as a
/// known setting.
pub(in crate::obs) fn map_monitor_type(monitor: MonitorType) -> Option<AudioMonitoring> {
    match monitor {
        MonitorType::None => Some(AudioMonitoring::Off),
        MonitorType::MonitorOnly => Some(AudioMonitoring::MonitorOnly),
        MonitorType::MonitorAndOutput => Some(AudioMonitoring::MonitorAndOutput),
        _ => None,
    }
}

/// The protocol monitor type for a monitoring command. The domain enum is closed.
pub(in crate::obs) fn to_obws_monitor_type(monitor: AudioMonitoring) -> MonitorType {
    match monitor {
        AudioMonitoring::Off => MonitorType::None,
        AudioMonitoring::MonitorOnly => MonitorType::MonitorOnly,
        AudioMonitoring::MonitorAndOutput => MonitorType::MonitorAndOutput,
    }
}

/// Convert one input's volume-meter channels to a decibel reading.
///
/// A reading with no channels, or with any negative or non-finite multiplier,
/// is kept but marked invalid, so it stays distinct from digital silence.
pub(super) fn map_input_levels(input: InputName, levels: &[[f32; 3]]) -> InputLevels {
    InputLevels {
        input,
        valid: !levels.is_empty()
            && levels
                .iter()
                .flatten()
                .all(|value| value.is_finite() && *value >= 0.0),
        channels: levels.iter().copied().map(map_channel_level).collect(),
    }
}

/// Convert OBS's `[magnitude, peak, inputPeak]` multipliers to decibels.
fn map_channel_level([magnitude, peak, input_peak]: [f32; 3]) -> ChannelLevel {
    ChannelLevel {
        magnitude_db: db_from_mul(magnitude),
        peak_db: db_from_mul(peak),
        input_peak_db: db_from_mul(input_peak),
    }
}

/// Convert OBS's single-precision level multiplier to decibels.
///
/// Zero, negative, and non-finite multipliers all mean "no signal" and map to
/// negative infinity rather than to a huge negative number, so callers can test
/// for silence without picking an arbitrary threshold.
pub(super) fn db_from_mul(mul: f32) -> Decibels {
    LinearGain::new(f64::from(mul)).to_db()
}

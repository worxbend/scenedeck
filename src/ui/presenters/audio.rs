//! Fader level readout text.
//!
//! The audio card readout and the Mixer page's inspection line report the
//! same level, so they share this formatter.

use crate::domain::audio::gain::VolumeDb;

pub(crate) fn fader_level_text(level: VolumeDb) -> String {
    let db = f64::from(level);
    if level.is_silence() {
        "-inf dB".to_string()
    } else if db.abs() < 0.05 {
        "0.0 dB".to_string()
    } else {
        format!("{db:.1} dB")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::audio::gain::Decibels;

    #[test]
    fn formats_db_for_live_controls() {
        let text = |db| fader_level_text(Decibels::new(db).fader_level());
        assert_eq!(text(f64::NEG_INFINITY), "-inf dB");
        assert_eq!(text(-120.0), "-inf dB");
        assert_eq!(text(0.01), "0.0 dB");
        assert_eq!(text(-6.24), "-6.2 dB");
    }
}

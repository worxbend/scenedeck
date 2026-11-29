//! Audio source text and style classes.
//!
//! The audio card readout and the Mixer page's inspection line report the
//! same level, so they share one formatter.

use i18n_embed_fl::fl;

use crate::controller::state::ActiveAudioStatus;
use crate::domain::audio::{gain::VolumeDb, input::AudioSourceScope};
use crate::infra::i18n::LANGUAGE_LOADER;

/// Text the Live page shows in place of the active scene's audio cards until
/// they are ready.
pub(crate) fn active_audio_notice(status: &ActiveAudioStatus) -> Option<String> {
    match status {
        ActiveAudioStatus::Ready => None,
        ActiveAudioStatus::Failed(error) => Some(format!(
            "{}: {}",
            fl!(LANGUAGE_LOADER, "mixer-error-title"),
            error.message
        )),
        _ => Some(fl!(LANGUAGE_LOADER, "mixer-loading-title")),
    }
}

/// The CSS class that colours an audio card's scope bar, as OBS colours
/// its mixer strips by where the source comes from.
pub(crate) const fn audio_scope_css_class(scope: AudioSourceScope) -> &'static str {
    match scope {
        AudioSourceScope::Global => "audio-scope-global",
        AudioSourceScope::ActiveScene => "audio-scope-active",
        AudioSourceScope::NestedScene => "audio-scope-nested",
        AudioSourceScope::Group => "audio-scope-group",
    }
}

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
    use crate::controller::state::MixerAudioError;
    use crate::domain::audio::gain::Decibels;

    #[test]
    fn active_audio_notice_follows_the_audio_status() {
        assert_eq!(active_audio_notice(&ActiveAudioStatus::Ready), None);
        for status in [ActiveAudioStatus::Missing, ActiveAudioStatus::Loading] {
            assert_eq!(
                active_audio_notice(&status).as_deref(),
                Some("Loading Mixer Audio")
            );
        }
        let failed = ActiveAudioStatus::Failed(MixerAudioError {
            scene: "Main".into(),
            message: "input list timed out".to_string(),
        });
        assert_eq!(
            active_audio_notice(&failed).as_deref(),
            Some("Mixer Audio Unavailable: input list timed out")
        );
    }

    #[test]
    fn formats_db_for_live_controls() {
        let text = |db| fader_level_text(Decibels::new(db).fader_level());
        assert_eq!(text(f64::NEG_INFINITY), "-inf dB");
        assert_eq!(text(-120.0), "-inf dB");
        assert_eq!(text(0.01), "0.0 dB");
        assert_eq!(text(-6.24), "-6.2 dB");
    }
}

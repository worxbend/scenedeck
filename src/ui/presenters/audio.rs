//! Audio source text and style classes.
//!
//! The audio card readout and the Mixer page's inspection line report the
//! same level, so they share one formatter.

use crate::fl;

use crate::controller::state::ActiveAudioStatus;
use crate::domain::audio::{gain::VolumeDb, input::AudioSourceScope};
use crate::domain::connection::status::ObsStatus;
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
        ActiveAudioStatus::Missing | ActiveAudioStatus::Loading => {
            Some(fl!(LANGUAGE_LOADER, "mixer-loading-title"))
        }
    }
}

/// The full-page notice the Mixer page shows while it has no scene to mix.
pub(crate) struct NoScenesNotice {
    pub(crate) icon_name: &'static str,
    pub(crate) title: String,
    pub(crate) description: String,
}

/// Why the Mixer has no scene: offline, still reading the scene list, or
/// connected to a collection OBS reported empty. Only the last is "no scenes".
/// `scene_list_observed` is whether OBS reported the bound collection's
/// scene list yet.
pub(crate) fn no_scenes_notice(status: &ObsStatus, scene_list_observed: bool) -> NoScenesNotice {
    if !status.is_connected() {
        NoScenesNotice {
            icon_name: "audio-volume-high-symbolic",
            title: fl!(LANGUAGE_LOADER, "mixer-empty-title"),
            description: fl!(LANGUAGE_LOADER, "mixer-empty-description"),
        }
    } else if !scene_list_observed {
        NoScenesNotice {
            icon_name: "view-refresh-symbolic",
            title: fl!(LANGUAGE_LOADER, "mixer-scenes-loading-title"),
            description: fl!(LANGUAGE_LOADER, "mixer-scenes-loading-description"),
        }
    } else {
        NoScenesNotice {
            icon_name: "audio-volume-high-symbolic",
            title: fl!(LANGUAGE_LOADER, "mixer-no-scenes-title"),
            description: fl!(LANGUAGE_LOADER, "mixer-no-scenes-description"),
        }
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
                Some("Loading mixer audio")
            );
        }
        let failed = ActiveAudioStatus::Failed(MixerAudioError {
            scene: "Main".into(),
            message: "input list timed out".to_string(),
        });
        assert_eq!(
            active_audio_notice(&failed).as_deref(),
            Some("Mixer audio unavailable: input list timed out")
        );
    }

    fn connected() -> ObsStatus {
        ObsStatus::Connected {
            obs_version: "fixture".into(),
        }
    }

    #[test]
    fn no_scenes_notice_asks_to_connect_while_offline() {
        let notice = no_scenes_notice(&ObsStatus::Disconnected, true);

        assert_eq!(notice.title, "No mixer data");
        assert_eq!(
            notice.description,
            "Connect to OBS to load scenes and audio sources."
        );
    }

    #[test]
    fn no_scenes_notice_waits_while_connected_before_the_scene_list_arrives() {
        let notice = no_scenes_notice(&connected(), false);

        assert_eq!(notice.icon_name, "view-refresh-symbolic");
        assert_eq!(notice.title, "Loading scenes");
    }

    #[test]
    fn no_scenes_notice_names_an_empty_collection_once_obs_reported_it() {
        let notice = no_scenes_notice(&connected(), true);

        assert_eq!(notice.title, "No scenes");
        assert_eq!(
            notice.description,
            "OBS has no scenes in this collection. Create a scene in OBS to mix its audio."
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

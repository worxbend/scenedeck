//! Operator sentences for a failed OBS request.
//!
//! The adapter returns [`AppError::Obs`] with a cause chain and a catalog
//! id. This module turns that into the active locale. Other [`AppError`]
//! variants keep the wording [`AppError::user_message`] already owns.

use crate::fl;

use super::LocalizedLabel;
use crate::domain::workspace::source::SourceReadWarning;
use crate::infra::error::{AppError, ObsErrorKind, ObsRequestError, ObsRetirement};
use crate::infra::i18n::LANGUAGE_LOADER;

/// The sentence an operator reads for `error`.
pub(crate) fn user_message(error: &AppError) -> String {
    match error {
        AppError::Obs(error) => {
            let detail = sentence(error);
            fl!(LANGUAGE_LOADER, "error-request", detail = detail.as_str())
        }
        other => other.user_message(),
    }
}

/// Why a retired connection stopped, in the active locale.
pub(crate) fn retirement_message(reason: ObsRetirement) -> String {
    match reason {
        ObsRetirement::Cancelled => fl!(LANGUAGE_LOADER, "obs-error-retired-cancelled"),
        ObsRetirement::Deadline => fl!(LANGUAGE_LOADER, "obs-error-retired-deadline"),
    }
}

fn sentence(error: &ObsRequestError) -> String {
    catalog_sentence(error).unwrap_or_else(|| error.to_string())
}

fn catalog_sentence(error: &ObsRequestError) -> Option<String> {
    let subject = error.subject.as_deref().unwrap_or("");
    let detail = error.cause();
    let text = match error.notice {
        ObsRequestError::THUMBNAIL_CANCELLED => {
            fl!(LANGUAGE_LOADER, "obs-error-thumbnail-cancelled")
        }
        ObsRequestError::SOURCE_BUDGET => fl!(LANGUAGE_LOADER, "obs-error-source-budget"),
        ObsRequestError::CONTAINER_BUDGET => fl!(LANGUAGE_LOADER, "obs-error-container-budget"),
        ObsRequestError::INPUT_BUDGET => fl!(LANGUAGE_LOADER, "obs-error-input-budget"),
        ObsRequestError::AUDIO_BUDGET => fl!(LANGUAGE_LOADER, "obs-error-audio-budget"),
        ObsRequestError::TEXT_BUILTIN => fl!(LANGUAGE_LOADER, "obs-error-text-builtin"),
        ObsRequestError::TEXT_FILE => fl!(LANGUAGE_LOADER, "obs-error-text-file"),
        ObsRequestError::SEEK_DURATION => fl!(LANGUAGE_LOADER, "obs-error-seek-duration"),
        ObsRequestError::SEEK_OUTSIDE => fl!(LANGUAGE_LOADER, "obs-error-seek-outside"),
        ObsRequestError::SCENE_MODE => fl!(LANGUAGE_LOADER, "control-scene-mode-changed"),
        ObsRequestError::INVALID_VOLUME => fl!(
            LANGUAGE_LOADER,
            "obs-error-invalid-volume",
            subject = subject
        ),
        ObsRequestError::INPUT_MUTE => fl!(
            LANGUAGE_LOADER,
            "obs-error-mute",
            subject = subject,
            detail = detail.as_str()
        ),
        ObsRequestError::INPUT_VOLUME => fl!(
            LANGUAGE_LOADER,
            "obs-error-volume",
            subject = subject,
            detail = detail.as_str()
        ),
        ObsRequestError::ITEM_VISIBILITY => fl!(
            LANGUAGE_LOADER,
            "obs-error-visibility",
            subject = subject,
            detail = detail.as_str()
        ),
        ObsRequestError::NAMED => fl!(
            LANGUAGE_LOADER,
            "obs-error-named",
            subject = subject,
            detail = detail.as_str()
        ),
        ObsRequestError::GATE_TIMEOUT if error.kind == ObsErrorKind::Timeout => {
            fl!(LANGUAGE_LOADER, "obs-error-gate-timeout")
        }
        ObsRequestError::STALE if error.kind == ObsErrorKind::Refused => {
            fl!(LANGUAGE_LOADER, "obs-error-stale")
        }
        ObsRequestError::CONNECTION_RETIRED if error.kind == ObsErrorKind::Disconnected => {
            fl!(LANGUAGE_LOADER, "obs-error-connection-retired")
        }
        _ => return None,
    };
    Some(text)
}

impl LocalizedLabel for SourceReadWarning {
    fn label(&self) -> String {
        match self {
            Self::TextDefaults { detail } => fl!(
                LANGUAGE_LOADER,
                "obs-error-text-defaults",
                detail = detail.as_str()
            ),
            Self::InputSettings { detail } => fl!(
                LANGUAGE_LOADER,
                "obs-error-input-settings",
                detail = detail.as_str()
            ),
            Self::Filters { detail } => {
                fl!(
                    LANGUAGE_LOADER,
                    "obs-error-filters",
                    detail = detail.as_str()
                )
            }
            Self::Media { detail } => {
                fl!(LANGUAGE_LOADER, "obs-error-media", detail = detail.as_str())
            }
            Self::AudioMute { detail } => fl!(
                LANGUAGE_LOADER,
                "obs-error-audio-mute",
                detail = detail.as_str()
            ),
            Self::AudioVolume { detail } => fl!(
                LANGUAGE_LOADER,
                "obs-error-audio-volume",
                detail = detail.as_str()
            ),
            Self::AdvancedAudio { detail } => fl!(
                LANGUAGE_LOADER,
                "obs-error-advanced-audio",
                detail = detail.as_str()
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cancelled_thumbnail_uses_the_catalog_sentence() {
        let error = AppError::Obs(ObsRequestError::new(
            ObsRequestError::THUMBNAIL_CANCELLED,
            ObsErrorKind::Refused,
            ObsRequestError::THUMBNAIL_CANCELLED,
            None,
            None,
        ));
        assert_eq!(
            user_message(&error),
            "OBS request failed: Thumbnail cancelled"
        );
    }

    #[test]
    fn a_mute_failure_names_the_input_and_the_cause() {
        let error = AppError::Obs(ObsRequestError::new(
            "GetInputMute",
            ObsErrorKind::Protocol,
            ObsRequestError::INPUT_MUTE,
            Some(std::sync::Arc::from("Mic")),
            Some(std::sync::Arc::new(std::io::Error::other("socket closed"))),
        ));
        let text = user_message(&error);
        assert!(text.contains("Mic mute unavailable"), "{text}");
        assert!(text.contains("socket closed"), "{text}");
    }

    #[test]
    fn a_gate_deadline_uses_its_catalog_id_not_the_cause_text() {
        let error = AppError::Obs(ObsRequestError::new(
            "GetSceneList",
            ObsErrorKind::Timeout,
            ObsRequestError::GATE_TIMEOUT,
            None,
            Some(std::sync::Arc::new(std::io::Error::other(
                "unrelated protocol text",
            ))),
        ));
        assert_eq!(
            user_message(&error),
            "OBS request failed: OBS did not answer before the request deadline; the outcome is unknown and the request was not retried"
        );
    }

    #[test]
    fn a_timeout_without_the_gate_id_keeps_the_cause() {
        let error = AppError::Obs(ObsRequestError::new(
            "GetSceneList",
            ObsErrorKind::Timeout,
            "",
            None,
            Some(std::sync::Arc::new(std::io::Error::other(
                "request deadline in the protocol text",
            ))),
        ));
        let text = user_message(&error);
        assert!(text.contains("protocol text"), "{text}");
        assert!(!text.contains("was not retried"), "{text}");
    }

    #[test]
    fn a_gate_id_with_the_wrong_kind_keeps_the_cause() {
        let error = AppError::Obs(ObsRequestError::new(
            "GetSceneList",
            ObsErrorKind::Protocol,
            ObsRequestError::GATE_TIMEOUT,
            None,
            Some(std::sync::Arc::new(std::io::Error::other("socket closed"))),
        ));
        let text = user_message(&error);
        assert!(text.contains("socket closed"), "{text}");
        assert!(!text.contains("was not retried"), "{text}");
    }
}

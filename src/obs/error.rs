//! Turn a gate or OBS failure into [`AppError`] without dropping the cause.
//!
//! The OBS client crate is named in this module. `infra` stores the cause
//! as a trait object and never sees that type.

use std::error::Error;
use std::fmt;
use std::sync::Arc;

use obws::responses::StatusCode;

use crate::domain::audio::command::AudioCommand;
use crate::domain::control::ControlAction;
use crate::domain::outputs::command::OutputCommand;
use crate::domain::program::command::ProgramCommand;
use crate::domain::workspace::command::SourceCommand;
use crate::domain::workspace::source::SourceReadWarning;
use crate::infra::error::{AppError, ObsErrorKind, ObsRequestError};

use super::requests::GateError;

/// Whether this OBS error is the non-audio rejection.
///
/// OBS 5.5 uses status 604 for an input with no audio and for other invalid
/// resource states, so only that code reads the protocol comment. Any other
/// code stays a real failure.
pub(super) fn is_definite_non_audio(error: &obws::error::Error) -> bool {
    const NON_AUDIO_INPUT: &str = "The specified input does not support audio.";
    let obws::error::Error::Api {
        code: StatusCode::InvalidResourceState,
        message: Some(message),
    } = error
    else {
        return false;
    };
    message == NON_AUDIO_INPUT
}

/// A gate failure as an [`AppError`], keeping the upstream cause.
pub(super) fn from_gate(request: &'static str, error: GateError) -> AppError {
    situated(request, None, error)
}

/// `from_gate` for a failure the operator sentence names.
pub(super) fn from_gate_about(request: &'static str, subject: &str, error: GateError) -> AppError {
    situated(request, Some(subject), error)
}

/// Scene-item visibility failed for `owner` / `item`.
pub(super) fn item_visibility(owner: &str, item: &str, error: GateError) -> AppError {
    from_gate_about("GetSceneItemEnabled", &format!("{owner} / {item}"), error)
}

/// SceneDeck refused before a request was sent.
pub(super) fn refused(request: &'static str) -> AppError {
    AppError::Obs(ObsRequestError::new(
        request,
        ObsErrorKind::Refused,
        request,
        None,
        None,
    ))
}

/// [`refused`] that names the input or item.
pub(super) fn refused_about(request: &'static str, subject: &str) -> AppError {
    AppError::Obs(ObsRequestError::new(
        request,
        ObsErrorKind::Refused,
        request,
        Some(Arc::from(subject)),
        None,
    ))
}

/// A parse failure or other protocol error that did not come from the gate.
pub(super) fn protocol(
    request: &'static str,
    source: impl Error + Send + Sync + 'static,
) -> AppError {
    AppError::Obs(ObsRequestError::new(
        request,
        ObsErrorKind::Protocol,
        "",
        None,
        Some(Arc::new(source)),
    ))
}

/// A static domain message carried as the cause, so the catalog can wrap it.
pub(super) fn static_cause(request: &'static str, message: &'static str) -> AppError {
    protocol(request, StaticReason(message))
}

/// The cause text stored on a source-detail warning, including OBS's comment.
pub(super) fn warning_detail(error: &GateError) -> String {
    match error {
        GateError::Upstream(source) => chain_reported(source),
        other => other.to_string(),
    }
}

pub(super) fn text_defaults(error: &GateError) -> SourceReadWarning {
    SourceReadWarning::TextDefaults {
        detail: warning_detail(error),
    }
}

pub(super) fn input_settings(error: &GateError) -> SourceReadWarning {
    SourceReadWarning::InputSettings {
        detail: warning_detail(error),
    }
}

pub(super) fn filters(error: &GateError) -> SourceReadWarning {
    SourceReadWarning::Filters {
        detail: warning_detail(error),
    }
}

pub(super) fn media(error: &GateError) -> SourceReadWarning {
    SourceReadWarning::Media {
        detail: warning_detail(error),
    }
}

pub(super) fn audio_mute(error: &GateError) -> SourceReadWarning {
    SourceReadWarning::AudioMute {
        detail: warning_detail(error),
    }
}

pub(super) fn audio_volume(error: &GateError) -> SourceReadWarning {
    SourceReadWarning::AudioVolume {
        detail: warning_detail(error),
    }
}

pub(super) fn advanced_audio(error: &GateError) -> SourceReadWarning {
    SourceReadWarning::AdvancedAudio {
        detail: warning_detail(error),
    }
}

/// The obs-websocket request a control sends, for the failure that carries it.
pub(super) fn control_request(action: &ControlAction) -> &'static str {
    match action {
        ControlAction::Program(ProgramCommand::ActivateScene { .. })
        | ControlAction::Program(ProgramCommand::SetProgram(_)) => "SetCurrentProgramScene",
        ControlAction::Program(ProgramCommand::SetStudioMode(_)) => "SetStudioModeEnabled",
        ControlAction::Program(ProgramCommand::Take) => "TriggerStudioModeTransition",
        ControlAction::Program(ProgramCommand::SetTransition(_)) => "SetCurrentSceneTransition",
        ControlAction::Program(ProgramCommand::SetTransitionDuration(_)) => {
            "SetCurrentSceneTransitionDuration"
        }
        ControlAction::Output(OutputCommand::SetRecordingPaused(paused)) => {
            if *paused {
                "PauseRecord"
            } else {
                "ResumeRecord"
            }
        }
        ControlAction::Output(OutputCommand::SplitRecording) => "SplitRecordFile",
        ControlAction::Output(OutputCommand::RecordChapter(_)) => "CreateRecordChapter",
        ControlAction::Output(OutputCommand::SetReplayActive(active)) => {
            if *active {
                "StartReplayBuffer"
            } else {
                "StopReplayBuffer"
            }
        }
        ControlAction::Output(OutputCommand::SaveReplay) => "SaveReplayBuffer",
        ControlAction::Output(OutputCommand::SetVirtualCamera(active)) => {
            if *active {
                "StartVirtualCam"
            } else {
                "StopVirtualCam"
            }
        }
        ControlAction::Source(SourceCommand::SetItemEnabled { .. }) => "SetSceneItemEnabled",
        ControlAction::Source(SourceCommand::Media { .. }) => "TriggerMediaInputAction",
        ControlAction::Source(SourceCommand::SeekMedia { .. }) => "SetMediaInputCursor",
        ControlAction::Source(SourceCommand::SetFilterEnabled { .. }) => "SetSourceFilterEnabled",
        ControlAction::Source(SourceCommand::SetText { .. }) => "SetInputSettings",
        ControlAction::Audio(AudioCommand::Mute { .. }) => "SetInputMute",
        ControlAction::Audio(AudioCommand::Volume { .. }) => "SetInputVolume",
        ControlAction::Audio(AudioCommand::Monitoring { .. }) => "SetInputAudioMonitorType",
        ControlAction::Audio(AudioCommand::SyncOffset { .. }) => "SetInputAudioSyncOffset",
        ControlAction::Audio(AudioCommand::Balance { .. }) => "SetInputAudioBalance",
        ControlAction::Audio(AudioCommand::Tracks { .. }) => "SetInputAudioTracks",
    }
}

fn situated(request: &'static str, subject: Option<&str>, error: GateError) -> AppError {
    let notice = notice_for(request, &error);
    let kind = kind_of(&error);
    AppError::Obs(ObsRequestError::new(
        request,
        kind,
        notice,
        subject.map(Arc::from),
        Some(cause_of(error)),
    ))
}

/// Catalog id for a sentence that is not the raw cause.
///
/// A request that already has a sentence keeps it, and the cause stays in
/// that sentence's detail. Otherwise a gate failure names itself, so the
/// catalog does not have to search the English cause text.
fn notice_for(request: &'static str, error: &GateError) -> &'static str {
    match request_notice(request) {
        "" => gate_notice(error),
        specific => specific,
    }
}

fn request_notice(request: &'static str) -> &'static str {
    match request {
        "GetInputMute" => ObsRequestError::INPUT_MUTE,
        "GetInputVolume" => ObsRequestError::INPUT_VOLUME,
        "GetSceneItemEnabled" => ObsRequestError::ITEM_VISIBILITY,
        "GetSceneItemList" | "GetGroupSceneItemList" => ObsRequestError::NAMED,
        _ => "",
    }
}

fn gate_notice(error: &GateError) -> &'static str {
    match error {
        GateError::Timeout => ObsRequestError::GATE_TIMEOUT,
        GateError::Stale => ObsRequestError::STALE,
        GateError::Retired => ObsRequestError::CONNECTION_RETIRED,
        GateError::Upstream(_) => "",
    }
}

fn kind_of(error: &GateError) -> ObsErrorKind {
    match error {
        GateError::Timeout => ObsErrorKind::Timeout,
        GateError::Retired => ObsErrorKind::Disconnected,
        GateError::Stale => ObsErrorKind::Refused,
        GateError::Upstream(obws::error::Error::Timeout) => ObsErrorKind::Timeout,
        GateError::Upstream(obws::error::Error::Disconnected) => ObsErrorKind::Disconnected,
        GateError::Upstream(obws::error::Error::Api { code, .. }) => kind_of_status(*code),
        GateError::Upstream(_) => ObsErrorKind::Protocol,
    }
}

fn kind_of_status(code: StatusCode) -> ObsErrorKind {
    match code {
        StatusCode::ResourceNotFound => ObsErrorKind::NotFound,
        StatusCode::MissingRequestField
        | StatusCode::MissingRequestData
        | StatusCode::InvalidRequestField
        | StatusCode::InvalidRequestFieldType
        | StatusCode::RequestFieldOutOfRange
        | StatusCode::RequestFieldEmpty
        | StatusCode::TooManyRequestFields
        | StatusCode::OutputRunning
        | StatusCode::OutputNotRunning
        | StatusCode::OutputPaused
        | StatusCode::OutputNotPaused
        | StatusCode::OutputDisabled
        | StatusCode::StudioModeActive
        | StatusCode::StudioModeNotActive
        | StatusCode::ResourceAlreadyExists
        | StatusCode::InvalidResourceType
        | StatusCode::NotEnoughResources
        | StatusCode::InvalidResourceState
        | StatusCode::InvalidInputKind
        | StatusCode::ResourceNotConfigurable
        | StatusCode::InvalidFilterKind
        | StatusCode::ResourceActionFailed
        | StatusCode::CannotAct => ObsErrorKind::Refused,
        StatusCode::ResourceCreationFailed | StatusCode::RequestProcessingFailed => {
            ObsErrorKind::Protocol
        }
        _ => ObsErrorKind::Protocol,
    }
}

fn cause_of(error: GateError) -> Arc<dyn Error + Send + Sync> {
    match error {
        GateError::Upstream(error) => Arc::new(ReportedObws(error)),
        other => Arc::new(TextError(other.to_string())),
    }
}

fn chain_reported(error: &obws::error::Error) -> String {
    let outer = reported_message(error);
    let inner = error.to_string();
    if inner.is_empty() || inner == outer {
        outer
    } else {
        format!("{outer}: {inner}")
    }
}

fn reported_message(error: &obws::error::Error) -> String {
    match error {
        obws::error::Error::Api {
            code,
            message: Some(message),
        } => format!("API error: {code:?}: {message}"),
        other => other.to_string(),
    }
}

/// obws's [`Error::Api`](obws::error::Error::Api) shows the code and drops the comment.
#[derive(Debug)]
struct ReportedObws(obws::error::Error);

impl fmt::Display for ReportedObws {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&reported_message(&self.0))
    }
}

impl Error for ReportedObws {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&self.0)
    }
}

#[derive(Debug)]
struct TextError(String);

impl fmt::Display for TextError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Error for TextError {}

#[derive(Debug)]
struct StaticReason(&'static str);

impl fmt::Display for StaticReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.0)
    }
}

impl Error for StaticReason {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_api_miss_keeps_the_comment_and_is_not_found() {
        let error = from_gate(
            "GetSceneList",
            GateError::Upstream(obws::error::Error::Api {
                code: StatusCode::ResourceNotFound,
                message: Some("no such scene".into()),
            }),
        );
        let AppError::Obs(error) = error else {
            panic!("typed request error");
        };
        assert_eq!(error.kind, ObsErrorKind::NotFound);
        let text = error.to_string();
        assert!(text.contains("no such scene"), "{text}");
        assert!(text.contains("API error"), "{text}");
    }

    #[test]
    fn a_gate_failure_names_its_catalog_id() {
        let cases = [
            (
                GateError::Timeout,
                ObsErrorKind::Timeout,
                ObsRequestError::GATE_TIMEOUT,
            ),
            (
                GateError::Stale,
                ObsErrorKind::Refused,
                ObsRequestError::STALE,
            ),
            (
                GateError::Retired,
                ObsErrorKind::Disconnected,
                ObsRequestError::CONNECTION_RETIRED,
            ),
        ];
        for (gate, kind, notice) in cases {
            let AppError::Obs(error) = from_gate("GetSceneList", gate) else {
                panic!("typed request error");
            };
            assert_eq!(error.kind, kind);
            assert_eq!(error.notice, notice);
        }
    }

    #[test]
    fn an_upstream_timeout_is_not_a_gate_deadline() {
        let AppError::Obs(error) = from_gate(
            "GetSceneList",
            GateError::Upstream(obws::error::Error::Timeout),
        ) else {
            panic!("typed request error");
        };
        assert_eq!(error.kind, ObsErrorKind::Timeout);
        assert!(error.notice.is_empty());
    }

    #[test]
    fn only_an_ambiguous_non_audio_status_reads_the_protocol_comment() {
        let non_audio = "The specified input does not support audio.";
        let api = |code, message| obws::error::Error::Api { code, message };
        assert!(is_definite_non_audio(&api(
            StatusCode::InvalidResourceState,
            Some(non_audio.into()),
        )));
        assert!(!is_definite_non_audio(&api(
            StatusCode::InvalidResourceState,
            Some("Audio monitoring is not available on this platform.".into()),
        )));
        assert!(!is_definite_non_audio(&api(
            StatusCode::InvalidResourceState,
            None,
        )));
        assert!(!is_definite_non_audio(&api(
            StatusCode::InvalidResourceState,
            Some("mock missing source".into()),
        )));
        assert!(!is_definite_non_audio(&api(
            StatusCode::InvalidInputKind,
            Some(non_audio.into()),
        )));
        assert!(!is_definite_non_audio(&api(
            StatusCode::ResourceNotFound,
            Some(non_audio.into()),
        )));
        assert!(!is_definite_non_audio(&obws::error::Error::Timeout));
    }

    #[test]
    fn a_named_mute_keeps_its_sentence_when_the_gate_times_out() {
        let AppError::Obs(error) = from_gate_about("GetInputMute", "Mic", GateError::Timeout)
        else {
            panic!("typed request error");
        };
        assert_eq!(error.notice, ObsRequestError::INPUT_MUTE);
        assert_eq!(error.kind, ObsErrorKind::Timeout);
    }
}

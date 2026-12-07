use crate::domain::audio::input::AudioInput;
use crate::domain::audio::meter::InputLevels;
use crate::domain::connection::{
    obs_lists::{CollectionList, ProfileList},
    server_info::ConnectionInfo,
};
use crate::domain::diagnostics::observation::{ObsStats, StreamHealth};
use crate::domain::kernel::identity::{InputName, ObsUuid, SceneName};
use crate::domain::outputs::output::{OutputKind, OutputRunState, OutputStatus};
use crate::domain::program::graph::SceneGraph;
use crate::domain::program::scene::SceneInventory;
use crate::domain::revision::Generation;
use crate::infra::error::AppError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputCommandFailureRecovery {
    message: String,
    fallback_status: OutputStatus,
    uncertain: bool,
}

impl OutputCommandFailureRecovery {
    pub fn with_failed_command_fallback_status(
        message: String,
        fallback_status: OutputStatus,
    ) -> Self {
        Self {
            message,
            fallback_status: fallback_status.settled_after_failed_command(),
            uncertain: false,
        }
    }

    pub(crate) fn outcome_unknown(message: String) -> Self {
        Self {
            message: format!("{message}; OBS command outcome unknown; command was not retried"),
            fallback_status: OutputStatus::new(false, OutputRunState::Unknown),
            uncertain: true,
        }
    }

    pub(crate) fn uncertain(&self) -> bool {
        self.uncertain
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn fallback_status(&self) -> &OutputStatus {
        &self.fallback_status
    }

    #[cfg(test)]
    pub(crate) fn for_test_unchecked(message: String, fallback_status: OutputStatus) -> Self {
        Self {
            message,
            fallback_status,
            uncertain: false,
        }
    }
}

/// What failed, so the UI can label it and run follow-up without string matching.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailedOperation {
    /// Any other OBS command.
    Command,
    Profile,
    ProfileReadback,
    Collection,
    CollectionReadback,
}

#[derive(Debug, Clone)]
pub enum AppEvent {
    /// Audit identity survives retirement/reconnect; only the same generation
    /// may apply its terminal state to current controls.
    SessionRetired(super::lifecycle::SessionRetirement),
    /// Every connection-owned publication is checked before any UI mutation.
    SessionEvent {
        generation: u64,
        collection: Option<u64>,
        event: Box<AppEvent>,
    },
    /// The mutation was accepted; subsequent readback is independent evidence.
    WorkspaceAcknowledged {
        epoch: Generation,
        sequence: Generation,
        result_id: Option<u64>,
    },
    /// A rejected command or failed readback does not imply a lost connection.
    CommandFailed {
        operation: FailedOperation,
        error: AppError,
    },
    /// Missed OBS notifications; snapshots resync, output evidence may have gaps.
    EventsResynchronized,
    GraphInvalidated,
    GraphFailed(AppError),
    /// Command completion, not a reusable topology observation.
    GraphRefreshRejected(AppError),
    ThumbnailLoaded {
        request: crate::domain::workspace::request::ThumbnailRequest,
        result: Result<Vec<u8>, String>,
    },
    WorkspaceMediaLoaded {
        epoch: Generation,
        sequence: Generation,
        input: InputName,
        result: Result<crate::domain::workspace::source::SourceDetail, String>,
    },
    WorkspaceLoaded {
        epoch: Generation,
        sequence: Generation,
        result_id: Option<u64>,
        acknowledged: bool,
        uncertain: bool,
        result: Result<Box<crate::domain::workspace::request::WorkspaceObservation>, String>,
        action: bool,
    },
    WorkspaceInvalidated,
    /// Values need readback; the last observed Studio mode remains valid.
    WorkspaceValuesChanged,
    StudioModeChanged(bool),
    VirtualCameraChanged(Option<bool>),
    WorkspaceScopeChanging,
    WorkspaceAudioFailed(String),
    PresetProgress {
        epoch: Generation,
        run: Generation,
        index: usize,
        outcome: crate::domain::audio::preset::PresetOutcome,
    },
    PresetRejected {
        epoch: Generation,
        run: Generation,
    },
    ReplaySaved(String),
    // Connection
    Connecting,
    Connected(ConnectionInfo),
    Disconnected,

    // Scenes
    SceneInventoryUpdated(SceneInventory),
    SceneRenamed {
        uuid: Option<ObsUuid>,
        old: SceneName,
        new: SceneName,
    },
    CurrentSceneChanged(SceneName),
    ProfilesUpdated(ProfileList),
    SceneCollectionsUpdated(CollectionList),

    /// The revision is issued before reads, or when a transport echo arrives.
    /// Graph invalidation/completion share scan ownership here; reconcile before
    /// applying GraphUpdated/GraphFailed so a superseded scan cannot become Ready.
    Observation {
        revision: u64,
        event: Box<AppEvent>,
    },
    ActiveAudioLoading {
        scene: Option<SceneName>,
    },
    ActiveAudioObserved {
        scene: Option<SceneName>,
        result: Result<Vec<AudioInput>, String>,
    },
    // Audio
    /// Completes only the exact GTK-issued current-scope Mixer request.
    MixerAudioInputsUpdated {
        request: crate::domain::audio::mixer::MixerAudioRequest,
        inputs: Vec<AudioInput>,
    },
    MixerAudioInputsFailed {
        request: crate::domain::audio::mixer::MixerAudioRequest,
        message: String,
    },
    InputMuteChanged {
        input: InputName,
        muted: bool,
    },
    InputVolumeChanged {
        input: InputName,
        volume_mul: f64,
        volume_db: f64,
    },
    /// Volume-meter levels for every input OBS is currently metering.
    ///
    /// High volume: OBS sends this about twenty times a second while connected.
    /// It is dropped rather than queued when the UI falls behind, so it must
    /// never be the only carrier of a state change.
    InputLevelsUpdated {
        levels: Vec<InputLevels>,
        observed_at: std::time::Instant,
    },

    // Outputs
    /// A completed StopRecord response supplies file evidence, not current run state.
    RecordingStopObserved {
        path: String,
        /// Conservative file ordering: the source command may predate a restart.
        command_at: std::time::Instant,
    },
    OutputReadbackFailed {
        kind: crate::domain::outputs::output::OutputKind,
        error: AppError,
        /// Request-start time; a later echo outranks this unavailable read.
        observed_at: std::time::Instant,
    },
    /// Monotonic request-start or transport-receipt time, before publication waits.
    OutputStatusUpdated(OutputKind, OutputStatus, std::time::Instant),
    /// Monotonic controller admission time, not the later GTK application time.
    OutputCommandPending(OutputKind, OutputStatus, std::time::Instant),
    OutputCommandSucceeded(OutputKind),
    OutputCommandFailed(OutputKind, OutputCommandFailureRecovery),

    // Graph
    GraphUpdated(SceneGraph),

    // Performance
    /// OBS performance snapshot plus a derived stream bitrate, if a prior
    /// sample exists to diff against, and stream output health when the
    /// `GetStreamStatus` read succeeded alongside it.
    StatsUpdated {
        observed_at: std::time::Instant,
        stats: ObsStats,
        bitrate_kbps: Option<f64>,
        stream: Option<StreamHealth>,
    },

    Error(AppError),
}

#[cfg(feature = "perf-trace")]
impl AppEvent {
    /// The variant name, for perf-trace spans.
    ///
    /// `SessionEvent` and `Observation` are delivery envelopes; their cost
    /// depends on what they carry, so they report the event inside.
    pub(crate) fn kind(&self) -> &'static str {
        match self {
            Self::SessionEvent { event, .. } | Self::Observation { event, .. } => event.kind(),
            Self::SessionRetired(_) => "SessionRetired",
            Self::WorkspaceAcknowledged { .. } => "WorkspaceAcknowledged",
            Self::CommandFailed { .. } => "CommandFailed",
            Self::EventsResynchronized => "EventsResynchronized",
            Self::GraphInvalidated => "GraphInvalidated",
            Self::GraphFailed(_) => "GraphFailed",
            Self::GraphRefreshRejected(_) => "GraphRefreshRejected",
            Self::ThumbnailLoaded { .. } => "ThumbnailLoaded",
            Self::WorkspaceMediaLoaded { .. } => "WorkspaceMediaLoaded",
            Self::WorkspaceLoaded { .. } => "WorkspaceLoaded",
            Self::WorkspaceInvalidated => "WorkspaceInvalidated",
            Self::WorkspaceValuesChanged => "WorkspaceValuesChanged",
            Self::StudioModeChanged(_) => "StudioModeChanged",
            Self::VirtualCameraChanged(_) => "VirtualCameraChanged",
            Self::WorkspaceScopeChanging => "WorkspaceScopeChanging",
            Self::WorkspaceAudioFailed(_) => "WorkspaceAudioFailed",
            Self::PresetProgress { .. } => "PresetProgress",
            Self::PresetRejected { .. } => "PresetRejected",
            Self::ReplaySaved(_) => "ReplaySaved",
            Self::Connecting => "Connecting",
            Self::Connected(_) => "Connected",
            Self::Disconnected => "Disconnected",
            Self::SceneInventoryUpdated(_) => "SceneInventoryUpdated",
            Self::SceneRenamed { .. } => "SceneRenamed",
            Self::CurrentSceneChanged(_) => "CurrentSceneChanged",
            Self::ProfilesUpdated(_) => "ProfilesUpdated",
            Self::SceneCollectionsUpdated(_) => "SceneCollectionsUpdated",
            Self::ActiveAudioLoading { .. } => "ActiveAudioLoading",
            Self::ActiveAudioObserved { .. } => "ActiveAudioObserved",
            Self::MixerAudioInputsUpdated { .. } => "MixerAudioInputsUpdated",
            Self::MixerAudioInputsFailed { .. } => "MixerAudioInputsFailed",
            Self::InputMuteChanged { .. } => "InputMuteChanged",
            Self::InputVolumeChanged { .. } => "InputVolumeChanged",
            Self::InputLevelsUpdated { .. } => "InputLevelsUpdated",
            Self::RecordingStopObserved { .. } => "RecordingStopObserved",
            Self::OutputReadbackFailed { .. } => "OutputReadbackFailed",
            Self::OutputStatusUpdated(..) => "OutputStatusUpdated",
            Self::OutputCommandPending(..) => "OutputCommandPending",
            Self::OutputCommandSucceeded(_) => "OutputCommandSucceeded",
            Self::OutputCommandFailed(..) => "OutputCommandFailed",
            Self::GraphUpdated(_) => "GraphUpdated",
            Self::StatsUpdated { .. } => "StatsUpdated",
            Self::Error(_) => "Error",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn output_status(active: bool, state: OutputRunState) -> OutputStatus {
        OutputStatus {
            duration_ms: None,
            active,
            state,
            detail: None,
            path_only: false,
        }
    }

    fn assert_non_transitioning(status: &OutputStatus) {
        assert!(
            !status.state.is_transitioning(),
            "expected non-transitioning status, got {:?}",
            status
        );
    }

    #[test]
    fn failed_output_command_recovery_normalizes_transition_fallback_before_storing() {
        for active in [false, true] {
            let expected_state = if active {
                OutputRunState::Active
            } else {
                OutputRunState::Inactive
            };

            for transition_state in [
                OutputRunState::Starting,
                OutputRunState::Stopping,
                OutputRunState::Reconnecting,
            ] {
                let recovery = OutputCommandFailureRecovery::with_failed_command_fallback_status(
                    "stream failed".to_string(),
                    output_status(active, transition_state),
                );

                assert_eq!(recovery.message(), "stream failed");
                assert_eq!(
                    recovery.fallback_status(),
                    &output_status(active, expected_state)
                );
                assert_non_transitioning(recovery.fallback_status());
            }
        }
    }

    #[cfg(feature = "perf-trace")]
    #[test]
    fn kind_names_the_variant() {
        assert_eq!(AppEvent::Disconnected.kind(), "Disconnected");
        assert_eq!(
            AppEvent::ReplaySaved("clip.mkv".into()).kind(),
            "ReplaySaved"
        );
    }

    #[cfg(feature = "perf-trace")]
    #[test]
    fn kind_names_the_event_inside_session_and_observation_envelopes() {
        let observed = AppEvent::Observation {
            revision: 3,
            event: Box::new(AppEvent::CurrentSceneChanged("Camera".into())),
        };
        let delivered = AppEvent::SessionEvent {
            generation: 1,
            collection: None,
            event: Box::new(observed),
        };

        assert_eq!(delivered.kind(), "CurrentSceneChanged");
    }
}

use crate::domain::kernel::identity::{InputName, SceneName};
use crate::domain::outputs::output::OutputKind;

#[derive(Debug, Clone)]
pub enum AppCommand {
    CaptureThumbnail(crate::domain::workspace::request::ThumbnailRequest),
    CancelThumbnails,
    /// New workspace work is scoped and never replayed after reconnecting.
    ReadWorkspace(crate::domain::workspace::request::WorkspaceRequest),
    WorkspaceAction {
        request: crate::domain::workspace::request::WorkspaceRequest,
        action: crate::domain::control::ControlAction,
        expected_text: Option<String>,
    },
    CancelWorkspace,
    RefreshWorkspaceMedia(crate::domain::workspace::request::WorkspaceRequest),
    // Connection lifecycle
    Connect,
    Disconnect,
    /// Re-fetch inventory + audio + graph from OBS without reconnecting.
    RefreshData,

    // Scene control
    SwitchPrimaryScene(SceneName),
    SetCurrentProfile(String),
    SetCurrentSceneCollection(String),

    // Audio
    ApplyAudioPreset(crate::domain::audio::preset::PresetPlan),
    CancelAudioPreset,
    SetInputMute {
        scope: crate::domain::kernel::scope::ProductionScope,
        input: InputName,
        muted: bool,
    },
    SetInputVolume {
        scope: crate::domain::kernel::scope::ProductionScope,
        input: InputName,
        volume_mul: f64,
    },
    RefreshMixerSceneAudio(crate::domain::audio::mixer::MixerAudioRequest),

    // Outputs
    SetOutput {
        kind: OutputKind,
        active: bool,
    },
    /// Poll `GetStats` and stream byte counters for the status bar.
    RefreshStats,
}

use crate::domain::audio::{mixer::MixerAudioRequest, preset::PresetPlan};
use crate::domain::connection::obs_lists::{CollectionName, ProfileName};
use crate::domain::control::ControlAction;
use crate::domain::kernel::identity::{InputName, SceneName};
use crate::domain::kernel::scope::ProductionScope;
use crate::domain::outputs::output::OutputKind;
use crate::domain::workspace::request::{ThumbnailRequest, WorkspaceRequest};

#[derive(Debug, Clone)]
pub enum AppCommand {
    CaptureThumbnail(ThumbnailRequest),
    CancelThumbnails,
    /// New workspace work is scoped and never replayed after reconnecting.
    ReadWorkspace(WorkspaceRequest),
    WorkspaceAction {
        request: WorkspaceRequest,
        action: ControlAction,
        expected_text: Option<String>,
    },
    CancelWorkspace,
    RefreshWorkspaceMedia(WorkspaceRequest),
    // Connection lifecycle
    Connect,
    Disconnect,
    /// Re-fetch inventory + audio + graph from OBS without reconnecting.
    RefreshData,

    // Scene control
    SwitchPrimaryScene(SceneName),
    SetCurrentProfile(ProfileName),
    SetCurrentSceneCollection(CollectionName),

    // Audio
    ApplyAudioPreset(PresetPlan),
    CancelAudioPreset,
    SetInputMute {
        scope: ProductionScope,
        input: InputName,
        muted: bool,
    },
    SetInputVolume {
        scope: ProductionScope,
        input: InputName,
        volume_mul: f64,
    },
    RefreshMixerSceneAudio(MixerAudioRequest),

    // Outputs
    SetOutput {
        kind: OutputKind,
        active: bool,
    },
    /// Poll `GetStats` and stream byte counters for the status bar.
    RefreshStats,
}

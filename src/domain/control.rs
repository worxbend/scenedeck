//! Native OBS operating controls. These values contain no protocol or GTK types.

use crate::domain::audio::gain::VolumeDb;
use crate::domain::kernel::identity::{InputName, SceneName};

pub use crate::domain::audio::settings::{
    AudioBalance, AudioMonitor, AudioSettings, AudioSyncOffset, AudioTracks,
};
pub use crate::domain::outputs::command::GlobalToggle;
pub use crate::domain::program::studio::TransitionDuration;
pub use crate::domain::workspace::command::MediaAction;
pub use crate::domain::workspace::source::{
    is_fresh, is_text_kind, ControlSnapshot, InventoryReadWarning, MediaState, MediaStatus,
    SourceDetail, SourceFilter, SourceItem,
};

impl ControlAction {
    pub fn global_toggle(&self) -> Option<GlobalToggle> {
        match self {
            Self::SetStudioMode(_) => Some(GlobalToggle::StudioMode),
            Self::SetVirtualCamera(_) => Some(GlobalToggle::VirtualCamera),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ControlAction {
    SetItemEnabled {
        owner: SceneName,
        item_id: i64,
        enabled: bool,
    },
    /// A click retains the observed mode as a precondition, never a cached target.
    ActivateScene {
        scene: SceneName,
        studio_enabled: bool,
    },
    SetStudioMode(bool),
    SetProgram(SceneName),
    Take,
    SetTransition(String),
    SetTransitionDuration(TransitionDuration),
    SetRecordingPaused(bool),
    SplitRecording,
    RecordChapter(String),
    SetReplayActive(bool),
    SaveReplay,
    SetVirtualCamera(bool),
    Media {
        input: InputName,
        action: MediaAction,
    },
    SeekMedia {
        input: InputName,
        position_ms: i64,
    },
    SetFilterEnabled {
        input: InputName,
        filter: String,
        enabled: bool,
    },
    SetText {
        input: InputName,
        text: String,
    },
    SetInputMuted {
        input: InputName,
        muted: bool,
    },
    SetInputVolumeDb {
        input: InputName,
        db: VolumeDb,
    },
    SetAudioMonitor {
        input: InputName,
        monitor: AudioMonitor,
    },
    SetAudioSync {
        input: InputName,
        offset: AudioSyncOffset,
    },
    SetAudioBalance {
        input: InputName,
        balance: AudioBalance,
    },
    SetAudioTracks {
        input: InputName,
        tracks: AudioTracks,
    },
}

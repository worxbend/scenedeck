//! Native OBS operating controls. These values contain no protocol or GTK types.

use crate::domain::audio::command::AudioCommand;
use crate::domain::kernel::identity::{InputName, SceneName};

use crate::domain::outputs::command::GlobalToggle;
use crate::domain::program::studio::TransitionDuration;
use crate::domain::workspace::command::MediaAction;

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
    Audio(AudioCommand),
}

impl From<AudioCommand> for ControlAction {
    fn from(command: AudioCommand) -> Self {
        Self::Audio(command)
    }
}

impl ControlAction {
    pub fn global_toggle(&self) -> Option<GlobalToggle> {
        match self {
            Self::SetStudioMode(_) => Some(GlobalToggle::StudioMode),
            Self::SetVirtualCamera(_) => Some(GlobalToggle::VirtualCamera),
            _ => None,
        }
    }
}

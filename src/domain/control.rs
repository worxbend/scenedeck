//! Native OBS operating controls. These values contain no protocol or GTK types.

use crate::domain::audio::command::AudioCommand;
use crate::domain::kernel::identity::{InputName, SceneName};

use crate::domain::outputs::command::{GlobalToggle, OutputCommand};
use crate::domain::program::command::ProgramCommand;
use crate::domain::workspace::command::MediaAction;

#[derive(Debug, Clone, PartialEq)]
pub enum ControlAction {
    SetItemEnabled {
        owner: SceneName,
        item_id: i64,
        enabled: bool,
    },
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
    Program(ProgramCommand),
    Output(OutputCommand),
    Audio(AudioCommand),
}

impl From<ProgramCommand> for ControlAction {
    fn from(command: ProgramCommand) -> Self {
        Self::Program(command)
    }
}

impl From<OutputCommand> for ControlAction {
    fn from(command: OutputCommand) -> Self {
        Self::Output(command)
    }
}

impl From<AudioCommand> for ControlAction {
    fn from(command: AudioCommand) -> Self {
        Self::Audio(command)
    }
}

impl ControlAction {
    pub fn global_toggle(&self) -> Option<GlobalToggle> {
        match self {
            Self::Program(ProgramCommand::SetStudioMode(_)) => Some(GlobalToggle::StudioMode),
            Self::Output(OutputCommand::SetVirtualCamera(_)) => Some(GlobalToggle::VirtualCamera),
            _ => None,
        }
    }
}

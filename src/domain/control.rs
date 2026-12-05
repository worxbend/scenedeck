//! Native OBS operating controls: one variant per bounded context, each
//! wrapping that context's command. These values contain no protocol or GTK
//! types. `resolution` checks a stored operator action against what the
//! operating view knows now and turns it into one of these controls.

pub(crate) mod resolution;

use crate::domain::audio::command::AudioCommand;
use crate::domain::outputs::command::{GlobalToggle, OutputCommand};
use crate::domain::program::command::ProgramCommand;
use crate::domain::workspace::command::SourceCommand;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ControlAction {
    Program(ProgramCommand),
    Output(OutputCommand),
    Audio(AudioCommand),
    Source(SourceCommand),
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

impl From<SourceCommand> for ControlAction {
    fn from(command: SourceCommand) -> Self {
        Self::Source(command)
    }
}

impl ControlAction {
    pub(crate) fn global_toggle(&self) -> Option<GlobalToggle> {
        match self {
            Self::Program(ProgramCommand::SetStudioMode(_)) => Some(GlobalToggle::StudioMode),
            Self::Output(OutputCommand::SetVirtualCamera(_)) => Some(GlobalToggle::VirtualCamera),
            _ => None,
        }
    }
}

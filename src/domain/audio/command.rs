//! Audio controls an operator sends to OBS for one input.

use crate::domain::audio::gain::VolumeDb;
use crate::domain::audio::settings::{AudioBalance, AudioMonitoring, AudioSyncOffset, AudioTracks};
use crate::domain::kernel::identity::InputName;

/// Each command sets one audio setting of one input.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum AudioCommand {
    Mute {
        input: InputName,
        muted: bool,
    },
    Volume {
        input: InputName,
        db: VolumeDb,
    },
    Monitoring {
        input: InputName,
        monitor: AudioMonitoring,
    },
    SyncOffset {
        input: InputName,
        offset: AudioSyncOffset,
    },
    Balance {
        input: InputName,
        balance: AudioBalance,
    },
    Tracks {
        input: InputName,
        tracks: AudioTracks,
    },
}

/// The audio setting a command writes, whatever value it carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum AudioSetting {
    Mute,
    Volume,
    Monitoring,
    SyncOffset,
    Balance,
    Tracks,
}

/// One audio setting of one input. Commands for the same input audio setting
/// overwrite each other in OBS, so only their order matters.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct InputAudioSetting {
    pub(crate) input: InputName,
    pub(crate) setting: AudioSetting,
}

impl AudioCommand {
    /// The input audio setting this command overwrites.
    pub(crate) fn input_setting(&self) -> InputAudioSetting {
        let (input, setting) = match self {
            Self::Mute { input, .. } => (input, AudioSetting::Mute),
            Self::Volume { input, .. } => (input, AudioSetting::Volume),
            Self::Monitoring { input, .. } => (input, AudioSetting::Monitoring),
            Self::SyncOffset { input, .. } => (input, AudioSetting::SyncOffset),
            Self::Balance { input, .. } => (input, AudioSetting::Balance),
            Self::Tracks { input, .. } => (input, AudioSetting::Tracks),
        };
        InputAudioSetting {
            input: input.clone(),
            setting,
        }
    }
}

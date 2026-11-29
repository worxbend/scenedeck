//! Audio controls an operator sends to OBS for one input.

use crate::domain::audio::gain::VolumeDb;
use crate::domain::audio::settings::{AudioBalance, AudioMonitoring, AudioSyncOffset, AudioTracks};
use crate::domain::kernel::identity::InputName;

/// Each command sets one audio setting of one input.
#[derive(Debug, Clone, PartialEq)]
pub enum AudioCommand {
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

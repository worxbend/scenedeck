//! An input's advanced audio settings: balance, sync offset, monitoring and
//! track routing. A control sends only a value inside the range OBS accepts.
//! An observation outside that range is stored at the nearest bound, so the
//! panel still shows a value the operator can edit.

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct AudioSettings {
    pub(crate) balance: AudioBalance,
    pub(crate) sync_offset_ms: AudioSyncOffset,
    pub(crate) monitor: AudioMonitoring,
    pub(crate) tracks: AudioTracks,
}

impl AudioSettings {
    /// Store an observation. Balance, offset, and tracks land inside the range OBS accepts.
    pub(crate) fn observed(
        balance: f32,
        sync_offset_ms: i64,
        monitor: AudioMonitoring,
        tracks: [bool; 6],
    ) -> Self {
        Self {
            balance: AudioBalance::clamped(balance),
            sync_offset_ms: AudioSyncOffset::clamped(sync_offset_ms),
            monitor,
            tracks: AudioTracks::from(tracks),
        }
    }
}

/// Where OBS plays an input for the operator to hear: nowhere, only on the
/// monitoring device, or there and in the output.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum AudioMonitoring {
    Off,
    MonitorOnly,
    MonitorAndOutput,
}

/// How far an input's audio is delayed against its video.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AudioSyncOffset(i64);

impl AudioSyncOffset {
    pub(crate) const MIN_MS: i64 = -950;
    pub(crate) const MAX_MS: i64 = 20_000;

    /// The nearest valid offset, for a control already bounded to this range.
    pub(crate) fn clamped(ms: i64) -> Self {
        Self(ms.clamp(Self::MIN_MS, Self::MAX_MS))
    }
}

impl TryFrom<i64> for AudioSyncOffset {
    type Error = &'static str;

    fn try_from(ms: i64) -> Result<Self, Self::Error> {
        if (Self::MIN_MS..=Self::MAX_MS).contains(&ms) {
            Ok(Self(ms))
        } else {
            Err("audio sync offset must be -950–20000 ms")
        }
    }
}

impl From<AudioSyncOffset> for i64 {
    fn from(offset: AudioSyncOffset) -> Self {
        offset.0
    }
}

/// Stereo balance: 0 is full left, 1 full right. Never NaN.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct AudioBalance(f32);

impl AudioBalance {
    pub(crate) const MIN: f32 = 0.0;
    pub(crate) const MAX: f32 = 1.0;
    /// OBS's default balance; a NaN control reading falls back to it.
    const CENTER: f32 = 0.5;

    /// The nearest valid balance, for a control already bounded to this range.
    pub(crate) fn clamped(balance: f32) -> Self {
        if balance.is_nan() {
            Self(Self::CENTER)
        } else {
            Self(balance.clamp(Self::MIN, Self::MAX))
        }
    }
}

impl TryFrom<f32> for AudioBalance {
    type Error = &'static str;

    fn try_from(balance: f32) -> Result<Self, Self::Error> {
        if (Self::MIN..=Self::MAX).contains(&balance) {
            Ok(Self(balance))
        } else {
            Err("audio balance must be between 0 and 1")
        }
    }
}

impl From<AudioBalance> for f32 {
    fn from(balance: AudioBalance) -> Self {
        balance.0
    }
}

/// OBS mixes every input into this many audio tracks.
const AUDIO_TRACK_COUNT: usize = 6;

/// Which audio tracks an input feeds, in OBS track order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AudioTracks([bool; AUDIO_TRACK_COUNT]);

impl From<[bool; AUDIO_TRACK_COUNT]> for AudioTracks {
    fn from(enabled: [bool; AUDIO_TRACK_COUNT]) -> Self {
        Self(enabled)
    }
}

impl AudioTracks {
    pub(crate) fn enabled(self) -> [bool; AUDIO_TRACK_COUNT] {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_sync_offset_accepts_only_its_inclusive_range() {
        for ms in [-950, 0, 20_000] {
            assert_eq!(AudioSyncOffset::try_from(ms).map(i64::from), Ok(ms));
        }
        for ms in [-951, 20_001, i64::MAX] {
            assert!(AudioSyncOffset::try_from(ms).is_err(), "{ms}");
        }
    }

    #[test]
    fn audio_balance_accepts_only_finite_unit_values() {
        for balance in [0.0, 0.25, 1.0] {
            assert_eq!(AudioBalance::try_from(balance).map(f32::from), Ok(balance));
        }
        for balance in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.01, 1.01] {
            assert!(AudioBalance::try_from(balance).is_err(), "{balance}");
        }
    }

    #[test]
    fn clamped_values_land_on_the_nearest_bound() {
        assert_eq!(i64::from(AudioSyncOffset::clamped(-2_000)), -950);
        assert_eq!(i64::from(AudioSyncOffset::clamped(i64::MAX)), 20_000);
        assert_eq!(f32::from(AudioBalance::clamped(-1.0)), 0.0);
        assert_eq!(f32::from(AudioBalance::clamped(f32::INFINITY)), 1.0);
        assert_eq!(f32::from(AudioBalance::clamped(f32::NAN)), 0.5);
    }

    #[test]
    fn audio_tracks_keep_obs_track_order() {
        let enabled = [true, false, true, false, false, true];
        assert_eq!(AudioTracks::from(enabled).enabled(), enabled);
    }
}

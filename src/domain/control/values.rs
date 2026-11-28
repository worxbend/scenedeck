//! Values a control command carries to OBS. Each one exists only inside the
//! range OBS accepts, so the adapter translates it and never re-checks it.

/// How long the current scene transition runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransitionDuration(i64);

impl TransitionDuration {
    pub const MIN_MS: i64 = 50;
    pub const MAX_MS: i64 = 20_000;

    /// The nearest valid duration, for a control already bounded to this range.
    pub fn clamped(ms: i64) -> Self {
        Self(ms.clamp(Self::MIN_MS, Self::MAX_MS))
    }
}

impl TryFrom<i64> for TransitionDuration {
    type Error = &'static str;

    fn try_from(ms: i64) -> Result<Self, Self::Error> {
        if (Self::MIN_MS..=Self::MAX_MS).contains(&ms) {
            Ok(Self(ms))
        } else {
            Err("transition duration must be 50–20000 ms")
        }
    }
}

impl From<TransitionDuration> for i64 {
    fn from(duration: TransitionDuration) -> Self {
        duration.0
    }
}

/// How far an input's audio is delayed against its video.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioSyncOffset(i64);

impl AudioSyncOffset {
    pub const MIN_MS: i64 = -950;
    pub const MAX_MS: i64 = 20_000;

    /// The nearest valid offset, for a control already bounded to this range.
    pub fn clamped(ms: i64) -> Self {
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
pub struct AudioBalance(f32);

impl AudioBalance {
    pub const MIN: f32 = 0.0;
    pub const MAX: f32 = 1.0;
    /// OBS's default balance; a NaN control reading falls back to it.
    pub const CENTER: f32 = 0.5;

    /// The nearest valid balance, for a control already bounded to this range.
    pub fn clamped(balance: f32) -> Self {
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
pub const AUDIO_TRACK_COUNT: usize = 6;

/// Which audio tracks an input feeds, in OBS track order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioTracks([bool; AUDIO_TRACK_COUNT]);

impl From<[bool; AUDIO_TRACK_COUNT]> for AudioTracks {
    fn from(enabled: [bool; AUDIO_TRACK_COUNT]) -> Self {
        Self(enabled)
    }
}

impl AudioTracks {
    pub fn enabled(self) -> [bool; AUDIO_TRACK_COUNT] {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transition_duration_accepts_only_its_inclusive_range() {
        for ms in [50, 1_000, 20_000] {
            assert_eq!(TransitionDuration::try_from(ms).map(i64::from), Ok(ms));
        }
        for ms in [i64::MIN, 0, 49, 20_001] {
            assert!(TransitionDuration::try_from(ms).is_err(), "{ms}");
        }
    }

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
        assert_eq!(i64::from(TransitionDuration::clamped(0)), 50);
        assert_eq!(i64::from(TransitionDuration::clamped(30_000)), 20_000);
        assert_eq!(i64::from(TransitionDuration::clamped(750)), 750);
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

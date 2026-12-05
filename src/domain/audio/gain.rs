//! Linear gain and decibels: the two scales OBS reports an input's level in,
//! and the fader levels SceneDeck lets an operator set.

use std::ops::RangeInclusive;

/// Fader levels in decibels. The floor is exact digital silence; the ceiling
/// is 0 dB by design, because SceneDeck's audio controls never boost.
pub(crate) const FADER_RANGE: RangeInclusive<f64> = -100.0..=0.0;

/// Linear gain an audio preset may store. Presets save observed OBS gain
/// exactly, and OBS gain can sit above 0 dB, so this range reaches past the
/// fader's ceiling on purpose.
pub(crate) const PRESET_RANGE: RangeInclusive<f64> = 0.0..=20.0;

const SILENCE_DB: f64 = *FADER_RANGE.start();
const CEILING_DB: f64 = *FADER_RANGE.end();

/// A linear gain multiplier as OBS reports it: 1.0 is 0 dB, 0.0 is silence.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LinearGain(f64);

impl LinearGain {
    pub(crate) const fn new(mul: f64) -> Self {
        Self(mul)
    }

    /// This gain in decibels; an invalid or nonpositive gain is silence.
    pub(crate) fn to_db(self) -> Decibels {
        if !self.0.is_finite() || self.0 <= 0.0 {
            Decibels(f64::NEG_INFINITY)
        } else {
            Decibels(20.0 * self.0.log10())
        }
    }

    /// The nearest gain the fader can reach; a non-finite gain is silence.
    pub(crate) fn clamped_to_fader(self) -> Self {
        if self.0.is_finite() {
            Self(self.0.clamp(0.0, VolumeDb(CEILING_DB).to_gain().0))
        } else {
            Self(0.0)
        }
    }

    /// The fader level that shows this gain.
    pub(crate) fn fader_level(self) -> VolumeDb {
        self.to_db().fader_level()
    }

    /// Whether OBS holds both gains as the same value. OBS keeps gain at
    /// single precision, so a gain read back matches the one sent only to
    /// f32 precision, even when SceneDeck stored it as f64.
    pub(crate) fn matches_at_obs_precision(self, other: Self) -> bool {
        self.0 as f32 == other.0 as f32
    }
}

impl From<LinearGain> for f64 {
    fn from(gain: LinearGain) -> Self {
        gain.0
    }
}

/// A level in decibels as observed; negative infinity is silence.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Decibels(f64);

impl Decibels {
    pub(crate) const fn new(db: f64) -> Self {
        Self(db)
    }

    /// The fader level that shows this level: it lands on the nearer bound
    /// when out of range, and on silence when it is not finite.
    pub(crate) fn fader_level(self) -> VolumeDb {
        if self.0.is_finite() {
            VolumeDb(self.0.clamp(SILENCE_DB, CEILING_DB))
        } else {
            VolumeDb(SILENCE_DB)
        }
    }
}

impl From<Decibels> for f64 {
    fn from(db: Decibels) -> Self {
        db.0
    }
}

/// A fader level SceneDeck sends to OBS: finite and inside [`FADER_RANGE`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct VolumeDb(f64);

impl VolumeDb {
    /// The nearest fader level; an infinity lands on its bound, NaN on silence.
    pub(crate) fn clamped(db: f64) -> Self {
        if db.is_nan() {
            Self(SILENCE_DB)
        } else {
            Self(db.clamp(SILENCE_DB, CEILING_DB))
        }
    }

    /// Whether this is the fader floor, which denotes exact digital silence.
    pub(crate) fn is_silence(self) -> bool {
        self.0 <= SILENCE_DB
    }

    /// The linear gain OBS applies at this level; the floor is exactly 0.0.
    pub(crate) fn to_gain(self) -> LinearGain {
        if self.is_silence() {
            LinearGain(0.0)
        } else {
            LinearGain(10.0_f64.powf(self.0 / 20.0))
        }
    }

    /// This level moved by `delta_db`, kept inside the fader range.
    pub(crate) fn nudged(self, delta_db: f64) -> Self {
        Self((self.0 + delta_db).clamp(SILENCE_DB, CEILING_DB))
    }
}

impl TryFrom<f64> for VolumeDb {
    type Error = &'static str;

    fn try_from(db: f64) -> Result<Self, Self::Error> {
        if FADER_RANGE.contains(&db) {
            Ok(Self(db))
        } else {
            Err("audio level must be -100–0 dB")
        }
    }
}

impl From<VolumeDb> for f64 {
    fn from(db: VolumeDb) -> Self {
        db.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_db_accepts_only_the_finite_fader_range() {
        for db in [SILENCE_DB, -6.0, CEILING_DB] {
            assert_eq!(VolumeDb::try_from(db).map(f64::from), Ok(db));
        }
        for db in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -100.1, 0.1] {
            assert!(VolumeDb::try_from(db).is_err(), "{db}");
        }
    }

    #[test]
    fn clamped_volume_db_stays_finite_and_in_range() {
        assert_eq!(f64::from(VolumeDb::clamped(-6.0)), -6.0);
        assert_eq!(f64::from(VolumeDb::clamped(-250.0)), SILENCE_DB);
        assert_eq!(f64::from(VolumeDb::clamped(f64::NEG_INFINITY)), SILENCE_DB);
        assert_eq!(f64::from(VolumeDb::clamped(f64::INFINITY)), CEILING_DB);
        assert_eq!(f64::from(VolumeDb::clamped(f64::NAN)), SILENCE_DB);
    }

    #[test]
    fn converts_db_to_volume_multiplier() {
        let gain = |db| f64::from(Decibels::new(db).fader_level().to_gain());
        assert_eq!(gain(f64::NEG_INFINITY), 0.0);
        assert!((gain(0.0) - 1.0).abs() < 0.0001);
        assert_eq!(gain(6.0), 1.0);
    }

    #[test]
    fn clamps_fine_adjustment_range() {
        let nudged = |db, delta| f64::from(Decibels::new(db).fader_level().nudged(delta));
        assert_eq!(nudged(-0.2, 1.0), 0.0);
        assert_eq!(nudged(6.0, 1.0), 0.0);
        assert_eq!(nudged(-99.8, -1.0), -100.0);
    }

    #[test]
    fn sanitizes_volume_multiplier_for_obs_mixer_range() {
        let clamped = |mul| f64::from(LinearGain::new(mul).clamped_to_fader());
        let ceiling = f64::from(VolumeDb(CEILING_DB).to_gain());
        assert_eq!(clamped(f64::NAN), 0.0);
        assert_eq!(clamped(-0.5), 0.0);
        assert_eq!(ceiling, 1.0);
        assert_eq!(clamped(ceiling + 1.0), 1.0);
    }

    #[test]
    fn maps_slider_position_to_obs_decibel_range() {
        let fader = |db| f64::from(Decibels::new(db).fader_level());
        let slider = |mul| f64::from(LinearGain::new(mul).fader_level());
        assert_eq!(fader(f64::NAN), -100.0);
        assert_eq!(fader(6.0), 0.0);
        assert_eq!(fader(-120.0), -100.0);
        assert_eq!(slider(2.0), 0.0);
        assert_eq!(slider(0.0), -100.0);
    }

    #[test]
    fn gains_match_when_obs_single_precision_cannot_tell_them_apart() {
        let sent = LinearGain::new(0.1);
        let read_back = LinearGain::new(f64::from(0.1_f32));
        assert!(sent.matches_at_obs_precision(read_back));
        assert!(!sent.matches_at_obs_precision(LinearGain::new(0.1001)));
    }

    #[test]
    fn nonsense_gain_is_silence_in_decibels() {
        for mul in [f64::NAN, f64::INFINITY, 0.0] {
            assert_eq!(f64::from(LinearGain::new(mul).to_db()), f64::NEG_INFINITY);
        }
    }

    #[test]
    fn every_fader_level_survives_a_round_trip_through_linear_gain() {
        // Every hundredth of a dB across the fader, both bounds included: the
        // floor goes to exact silence (0.0, then -inf dB) and must come back
        // to the floor, not to some other level.
        for step in 0..=10_000 {
            let db = SILENCE_DB + f64::from(step) / 100.0;
            let level = VolumeDb::try_from(db).expect("inside the fader range");
            let back = f64::from(level.to_gain().fader_level());
            assert!((back - db).abs() < 1e-9, "{db} dB came back as {back} dB");
        }
    }
}

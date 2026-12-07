//! Audio level metering — the values behind the mixer volume meters.
//!
//! OBS reports levels roughly twenty times a second. This module holds the
//! decibel form of those readings, the zone thresholds the meter is read
//! against, and the rules that decide when a reading is evidence of signal or
//! silence; the OBS adapter converts the wire multipliers. The decay, hold, and
//! drawing rules live in [`ballistics`].

use std::time::Duration;

use crate::domain::audio::gain::Decibels;
use crate::domain::kernel::identity::InputName;
use crate::domain::revision::Generation;

pub(crate) mod ballistics;

/// Quietest level the meter shows. Anything below reads as empty.
pub(crate) const METER_FLOOR_DB: f64 = -60.0;
/// Loudest level the meter shows; OBS clamps input levels at unity.
pub(crate) const METER_CEILING_DB: f64 = 0.0;
/// Pre-fader peak, in decibels, at or above which an input is clipping.
pub(crate) const CLIP_DB: f64 = 0.0;
/// Level at which the meter leaves the green zone.
const METER_WARNING_DB: f64 = -20.0;
/// Level at which the meter enters the red zone.
const METER_ERROR_DB: f64 = -9.0;
/// Post-fader peak at or below which an input counts as silent.
const SIGNAL_FLOOR_DB: f64 = -50.0;
/// Oldest meter reading a health alert or a preflight check still trusts.
/// OBS pushes levels about every 50 ms, so this outlasts dozens of late pushes.
pub(crate) const METER_SAMPLE_MAX_AGE: Duration = Duration::from_secs(2);

/// Which of the meter's three zones a level falls in.
///
/// The thresholds match OBS Studio's own volume meter, so a level that looks
/// safe in OBS looks safe here.
#[derive(Debug, Default, Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub(crate) enum MeterZone {
    /// Green: background music, alerts, and anything that should stay under the
    /// voice.
    #[default]
    Nominal,
    /// Yellow: speech sits in the upper part of this zone, game audio lower.
    Warning,
    /// Red: close to clipping. Speech peaks may touch the lower edge.
    Error,
}

impl MeterZone {
    /// Zones from quietest to loudest, the order they stack up the meter.
    pub(crate) const ALL: [Self; 3] = [Self::Nominal, Self::Warning, Self::Error];

    /// Decibel span this zone covers, as `(low, high)`.
    ///
    /// The spans tile the whole meter with no gaps, so a bar drawn zone by zone
    /// leaves no seams.
    pub(crate) const fn span(self) -> (f64, f64) {
        match self {
            Self::Nominal => (METER_FLOOR_DB, METER_WARNING_DB),
            Self::Warning => (METER_WARNING_DB, METER_ERROR_DB),
            Self::Error => (METER_ERROR_DB, METER_CEILING_DB),
        }
    }

    /// Zone a decibel level falls into.
    ///
    /// Walks [`Self::ALL`] from quiet to loud and keeps the last span whose low
    /// bound the level meets. Below the floor, that is [`Self::Nominal`].
    pub(crate) fn for_db(db: f64) -> Self {
        let mut zone = Self::Nominal;
        for candidate in Self::ALL {
            if db >= candidate.span().0 {
                zone = candidate;
            }
        }
        zone
    }
}

/// One channel's reading from a single OBS volume-meter update.
///
/// All three values are decibels relative to full scale. Digital silence is
/// negative infinity.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ChannelLevel {
    /// Sound pressure — the closest of the three to perceived loudness.
    pub(crate) magnitude_db: Decibels,
    /// Sample peak after OBS applies the input's fader.
    pub(crate) peak_db: Decibels,
    /// Sample peak before the fader, so it shows what the device sends in.
    pub(crate) input_peak_db: Decibels,
}

/// The channels reported for one input in a single update.
///
/// Channel order is OBS's: mono has one, stereo is left then right, and
/// surround runs front left, front right, front centre, LFE, rear left, rear
/// right, side left, side right.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct InputLevels {
    /// Input the reading belongs to.
    pub(crate) input: InputName,
    /// Preserve malformed transport values before display conversion maps them to silence.
    pub(crate) valid: bool,
    /// One entry per active channel.
    pub(crate) channels: Vec<ChannelLevel>,
}

impl InputLevels {
    /// Whether any channel's post-fader peak rises above [`SIGNAL_FLOOR_DB`].
    pub(crate) fn has_signal(&self) -> bool {
        self.channels
            .iter()
            .any(|channel| f64::from(channel.peak_db) > SIGNAL_FLOOR_DB)
    }

    /// Whether any channel's pre-fader peak is at or above [`CLIP_DB`].
    pub(crate) fn is_clipping(&self) -> bool {
        self.channels
            .iter()
            .any(|channel| f64::from(channel.input_peak_db) >= CLIP_DB)
    }
}

/// Which peaks every channel of a reading must report as a level or as digital
/// silence before the reading counts as evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MeterEvidence {
    /// The post-fader peak only: all that the preflight signal check reads.
    PostFader,
    /// Both peaks: health alerts read the post-fader peak for silence and the
    /// pre-fader peak for clipping.
    PostAndPreFader,
}

impl MeterEvidence {
    fn trusts(self, channel: &ChannelLevel) -> bool {
        let level_or_silence = |db: Decibels| {
            let db = f64::from(db);
            db.is_finite() || db == f64::NEG_INFINITY
        };
        match self {
            Self::PostFader => level_or_silence(channel.peak_db),
            Self::PostAndPreFader => {
                level_or_silence(channel.peak_db) && level_or_silence(channel.input_peak_db)
            }
        }
    }
}

/// The most recent levels for every input OBS is currently metering.
///
/// Meter widgets poll this rather than being pushed to: OBS sends one update
/// for every active input about twenty times a second, and a widget only needs
/// its own input's row on the frames it actually draws. The sequence number
/// tells a widget whether it has already consumed the reading it is looking at,
/// which is what lets an input that stopped reporting decay to silence instead
/// of freezing on its last value.
#[derive(Debug, Default, Clone)]
pub(crate) struct InputLevelSnapshot {
    /// Receipt time from the OBS event reader, not the later GTK publication.
    pub(crate) observed_at: Option<std::time::Instant>,
    sequence: Generation,
    levels: std::collections::HashMap<InputName, InputLevels>,
}

impl InputLevelSnapshot {
    /// Replace the snapshot with a fresh set of readings.
    pub(crate) fn update_at(&mut self, levels: Vec<InputLevels>, observed_at: std::time::Instant) {
        self.observed_at = Some(observed_at);
        self.sequence.advance();
        let mut previous = std::mem::take(&mut self.levels);
        for mut entry in levels {
            if let Some((key, _)) = self.levels.remove_entry(entry.input.as_str()) {
                entry.valid = false;
                self.levels.insert(key, entry);
                continue;
            }
            let key = match previous.remove_entry(entry.input.as_str()) {
                Some((key, _)) => key,
                None => entry.input.clone(),
            };
            self.levels.insert(key, entry);
        }
    }

    /// Forget every reading, e.g. when the OBS connection drops.
    pub(crate) fn clear(&mut self) {
        self.observed_at = None;
        if self.levels.is_empty() {
            return;
        }
        self.sequence.advance();
        self.levels.clear();
    }

    /// Counter that changes on every update, including one that clears levels.
    pub(crate) const fn sequence(&self) -> Generation {
        self.sequence
    }

    /// Latest reading for one input, if OBS reported it in the last update.
    pub(crate) fn get(&self, input: &str) -> Option<&InputLevels> {
        self.levels.get(input)
    }

    /// Latest reading for one input and its receipt time, when it can serve as
    /// evidence: OBS sent the input once in the update, with at least one
    /// channel, and every channel passes `evidence`.
    pub(crate) fn trusted(
        &self,
        input: &str,
        evidence: MeterEvidence,
    ) -> Option<(&InputLevels, std::time::Instant)> {
        self.get(input).zip(self.observed_at).filter(|(levels, _)| {
            levels.valid
                && !levels.channels.is_empty()
                && levels
                    .channels
                    .iter()
                    .all(|channel| evidence.trusts(channel))
        })
    }

    /// Test-only. True when the last update reported no inputs.
    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.levels.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;
    use crate::domain::test_support::meter::input_levels_from_mul;

    /// Loudest peak across all channels, or `None` when the input is silent.
    fn loudest_peak_db(levels: &InputLevels) -> Option<f64> {
        levels
            .channels
            .iter()
            .map(|channel| f64::from(channel.peak_db))
            .filter(|db| db.is_finite())
            .fold(None, |loudest: Option<f64>, db| {
                Some(loudest.map_or(db, |current| current.max(db)))
            })
    }

    #[test]
    fn duplicate_input_names_cannot_supply_trusted_meter_evidence() {
        let mut snapshot = InputLevelSnapshot::default();
        snapshot.update_at(
            vec![
                input_levels_from_mul("Mic".into(), &[[0.0; 3]]),
                input_levels_from_mul("Mic".into(), &[[0.1; 3]]),
            ],
            Instant::now(),
        );
        assert!(!snapshot.get("Mic").unwrap().valid);
        snapshot.update_at(
            vec![input_levels_from_mul("Mic".into(), &[[0.0; 3]])],
            Instant::now(),
        );
        assert!(snapshot.get("Mic").unwrap().valid);
    }

    fn reading(peak_db: f64, input_peak_db: f64) -> InputLevelSnapshot {
        let mut snapshot = InputLevelSnapshot::default();
        snapshot.update_at(
            vec![InputLevels {
                input: "Mic".into(),
                valid: true,
                channels: vec![ChannelLevel {
                    magnitude_db: Decibels::new(peak_db),
                    peak_db: Decibels::new(peak_db),
                    input_peak_db: Decibels::new(input_peak_db),
                }],
            }],
            Instant::now(),
        );
        snapshot
    }

    #[test]
    fn clipping_is_a_pre_fader_peak_at_full_scale() {
        let mut levels = InputLevels {
            input: "Mic".into(),
            valid: true,
            channels: vec![ChannelLevel {
                magnitude_db: Decibels::new(-12.0),
                peak_db: Decibels::new(-12.0),
                input_peak_db: Decibels::new(CLIP_DB - 0.1),
            }],
        };
        assert!(!levels.is_clipping());
        levels.channels[0].input_peak_db = Decibels::new(CLIP_DB);
        assert!(levels.is_clipping());
    }

    #[test]
    fn each_evidence_rule_checks_only_the_peaks_it_reads() {
        let trusted =
            |snapshot: &InputLevelSnapshot, evidence| snapshot.trusted("Mic", evidence).is_some();
        let bad_pre_fader = reading(-12.0, f64::NAN);
        assert!(trusted(&bad_pre_fader, MeterEvidence::PostFader));
        assert!(!trusted(&bad_pre_fader, MeterEvidence::PostAndPreFader));
        let silent = reading(f64::NEG_INFINITY, f64::NEG_INFINITY);
        assert!(trusted(&silent, MeterEvidence::PostAndPreFader));
        for bad in [f64::NAN, f64::INFINITY] {
            assert!(!trusted(&reading(bad, -12.0), MeterEvidence::PostFader));
        }
        assert!(reading(-12.0, -12.0)
            .trusted("Other", MeterEvidence::PostFader)
            .is_none());
    }

    #[test]
    fn signal_starts_above_the_floor() {
        let has_signal = |peak_db| {
            reading(peak_db, peak_db)
                .get("Mic")
                .is_some_and(InputLevels::has_signal)
        };
        assert!(!has_signal(SIGNAL_FLOOR_DB));
        assert!(has_signal(SIGNAL_FLOOR_DB + 0.1));
        assert!(!has_signal(f64::NEG_INFINITY));
    }

    #[test]
    fn zones_match_the_obs_thresholds() {
        assert_eq!(MeterZone::for_db(-60.0), MeterZone::Nominal);
        assert_eq!(MeterZone::for_db(-20.1), MeterZone::Nominal);
        assert_eq!(MeterZone::for_db(-20.0), MeterZone::Warning);
        assert_eq!(MeterZone::for_db(-9.1), MeterZone::Warning);
        assert_eq!(MeterZone::for_db(-9.0), MeterZone::Error);
        assert_eq!(MeterZone::for_db(0.0), MeterZone::Error);
        assert_eq!(MeterZone::for_db(f64::NEG_INFINITY), MeterZone::Nominal);
    }

    #[test]
    fn zone_spans_tile_the_whole_meter_without_gaps() {
        let spans: Vec<(f64, f64)> = MeterZone::ALL.iter().map(|zone| zone.span()).collect();

        assert_eq!(spans.first().unwrap().0, METER_FLOOR_DB);
        assert_eq!(spans.last().unwrap().1, METER_CEILING_DB);
        assert!(spans.windows(2).all(|pair| pair[0].1 == pair[1].0));
        assert!(spans.iter().all(|(low, high)| low < high));
        // The match names every variant, so one left out of ALL fails this test.
        let _exhaustive: fn(MeterZone) = |zone| match zone {
            MeterZone::Nominal | MeterZone::Warning | MeterZone::Error => {}
        };
        for zone in [MeterZone::Nominal, MeterZone::Warning, MeterZone::Error] {
            assert!(MeterZone::ALL.contains(&zone) && MeterZone::for_db(zone.span().0) == zone);
        }
    }

    #[test]
    fn zones_order_from_quiet_to_loud() {
        assert!(MeterZone::Nominal < MeterZone::Warning);
        assert!(MeterZone::Warning < MeterZone::Error);
    }

    #[test]
    fn loudest_peak_ignores_silent_channels() {
        let levels = input_levels_from_mul(
            "Desktop".into(),
            &[[0.0, 0.0, 0.0], [0.5, 0.5, 0.5], [0.1, 0.25, 0.25]],
        );

        let loudest = loudest_peak_db(&levels).unwrap();
        assert!((loudest - (-6.0206)).abs() < 1e-3);
    }

    #[test]
    fn loudest_peak_is_none_for_a_fully_silent_input() {
        let levels = input_levels_from_mul("Muted".into(), &[[0.0, 0.0, 0.0]]);

        assert_eq!(loudest_peak_db(&levels), None);
        assert_eq!(
            loudest_peak_db(&input_levels_from_mul("None".into(), &[])),
            None
        );
    }

    #[test]
    fn a_snapshot_hands_out_the_latest_reading_per_input() {
        let mut snapshot = InputLevelSnapshot::default();
        assert!(snapshot.is_empty());

        snapshot.update_at(
            vec![
                input_levels_from_mul("Mic".into(), &[[0.5, 0.5, 0.5]]),
                input_levels_from_mul("Music".into(), &[[0.25, 0.25, 0.25]]),
            ],
            Instant::now(),
        );
        let first = snapshot.sequence();

        assert_eq!(snapshot.get("Mic").unwrap().channels.len(), 1);
        assert!(snapshot.get("Missing").is_none());

        // An input that stops reporting drops out of the next update entirely.
        snapshot.update_at(
            vec![input_levels_from_mul("Mic".into(), &[[0.5, 0.5, 0.5]])],
            Instant::now(),
        );

        assert!(snapshot.get("Music").is_none());
        assert_ne!(snapshot.sequence(), first);
    }

    #[test]
    fn clearing_a_snapshot_moves_the_sequence_only_when_it_had_levels() {
        let mut snapshot = InputLevelSnapshot::default();
        snapshot.update_at(
            vec![input_levels_from_mul("Mic".into(), &[[0.5, 0.5, 0.5]])],
            Instant::now(),
        );

        snapshot.clear();
        let cleared = snapshot.sequence();
        assert!(snapshot.is_empty());
        assert!(snapshot.get("Mic").is_none());

        snapshot.clear();
        assert_eq!(snapshot.sequence(), cleared);
    }
}

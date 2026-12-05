//! How much movement the interface may use.

use crate::domain::kernel::string_enum::string_enum_serde;

/// How much movement the interface is allowed to use.
///
/// Animation is not decoration here: a recording indicator that pulses is
/// readable from across a room in a way that a static red dot is not. But
/// constant movement is actively harmful for some people — it can trigger
/// motion sickness, and it pulls attention away from the thing you are
/// actually doing. So the choice belongs to the user, in three steps rather
/// than an on/off switch:
///
/// * `Full` — looping animations play (the recording dot pulses continuously).
/// * `Reduced` — state *changes* still animate briefly so you can see that
///   something happened, but nothing loops forever. This is also what `Full`
///   degrades to when the desktop itself asks for reduced motion.
/// * `Off` — no animation at all; state is carried by colour, icon and text.
///
/// Every state remains readable at `Off`: animation only ever reinforces
/// information that is already shown some other way.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MotionLevel {
    #[default]
    Full,
    Reduced,
    Off,
}

impl MotionLevel {
    /// All levels in the order they should appear in the Settings picker.
    pub(crate) const ALL: [Self; 3] = [Self::Full, Self::Reduced, Self::Off];

    /// Persisted config value.
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Reduced => "reduced",
            Self::Off => "off",
        }
    }

    /// Whether looping animations are allowed to run at this level.
    pub(crate) const fn allows_looping(self) -> bool {
        matches!(self, Self::Full)
    }

    /// Whether one-shot transitions between states are allowed to run.
    pub(crate) const fn allows_transitions(self) -> bool {
        matches!(self, Self::Full | Self::Reduced)
    }

    /// The level to actually use once the desktop's own "reduce motion"
    /// accessibility preference is taken into account.
    ///
    /// A user who has asked their whole desktop to calm down should not have
    /// to find SceneDeck's setting as well, so `Full` is demoted to `Reduced`.
    /// `Off` is never promoted: an explicit "no motion" always wins.
    pub(crate) const fn resolve(self, desktop_allows_animation: bool) -> Self {
        match self {
            Self::Full if !desktop_allows_animation => Self::Reduced,
            other => other,
        }
    }
}

impl std::str::FromStr for MotionLevel {
    /// Parsing never fails: unknown persisted values fall back to `Full`.
    type Err = std::convert::Infallible;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s {
            "reduced" => Self::Reduced,
            "off" => Self::Off,
            _ => Self::Full,
        })
    }
}

string_enum_serde!(MotionLevel);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_motion_level_falls_back_to_full() {
        let motion: MotionLevel = serde_json::from_str("\"future-motion\"").unwrap();

        assert_eq!(motion, MotionLevel::Full);
    }

    #[test]
    fn motion_level_round_trips_through_persisted_string() {
        for level in MotionLevel::ALL {
            assert_eq!(level.as_str().parse::<MotionLevel>(), Ok(level));
            assert_eq!(
                serde_json::to_string(&level).unwrap(),
                format!("\"{}\"", level.as_str())
            );
        }
    }

    #[test]
    fn only_full_motion_loops_but_reduced_still_shows_state_changes() {
        assert!(MotionLevel::Full.allows_looping());
        assert!(!MotionLevel::Reduced.allows_looping());
        assert!(!MotionLevel::Off.allows_looping());

        assert!(MotionLevel::Full.allows_transitions());
        assert!(MotionLevel::Reduced.allows_transitions());
        assert!(!MotionLevel::Off.allows_transitions());
    }

    #[test]
    fn desktop_reduce_motion_demotes_full_but_never_promotes_off() {
        assert_eq!(MotionLevel::Full.resolve(false), MotionLevel::Reduced);
        assert_eq!(MotionLevel::Full.resolve(true), MotionLevel::Full);
        assert_eq!(MotionLevel::Reduced.resolve(false), MotionLevel::Reduced);
        assert_eq!(MotionLevel::Off.resolve(false), MotionLevel::Off);
        assert_eq!(MotionLevel::Off.resolve(true), MotionLevel::Off);
    }
}

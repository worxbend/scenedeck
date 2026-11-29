//! Studio Mode, Program and Preview, and the scene transition OBS runs.

use crate::domain::kernel::identity::SceneName;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct StudioState {
    pub enabled: Option<bool>,
    pub program: Option<SceneName>,
    pub preview: Option<SceneName>,
    pub transitions: Vec<String>,
    pub transition: Option<String>,
    pub transition_duration_ms: Option<i64>,
    pub transition_fixed: bool,
}

/// How long the current scene transition runs. It exists only inside the
/// range OBS accepts, so the adapter translates it and never re-checks it.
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
    fn transition_duration_clamps_to_the_nearest_bound() {
        assert_eq!(i64::from(TransitionDuration::clamped(0)), 50);
        assert_eq!(i64::from(TransitionDuration::clamped(30_000)), 20_000);
        assert_eq!(i64::from(TransitionDuration::clamped(750)), 750);
    }
}

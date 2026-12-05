//! Studio Mode, Program and Preview, and the scene transition OBS runs.

use crate::domain::kernel::identity::{obs_name, SceneName};

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct StudioState {
    pub(crate) mode: StudioMode,
    pub(crate) program: Option<SceneName>,
    pub(crate) transitions: Vec<TransitionName>,
    /// `None` when OBS did not report the current transition.
    pub(crate) transition: Option<CurrentTransition>,
}

obs_name!(
    /// The name of an OBS scene transition, `transitionName` in the
    /// protocol. OBS keeps it unique, and the user can rename it.
    TransitionName
);

/// The scene transition OBS runs now.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CurrentTransition {
    pub(crate) name: TransitionName,
    /// `None` when the transition fixes its own duration, or OBS reports
    /// none, so there is no duration to edit.
    pub(crate) duration: Option<TransitionDuration>,
}

/// Whether OBS runs Studio Mode. Only Studio Mode has a Preview, so a Preview
/// cannot outlive the mode it belongs to.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) enum StudioMode {
    /// OBS has not reported the mode, or the read failed.
    #[default]
    Unknown,
    Off,
    On {
        preview: Option<SceneName>,
    },
}

impl StudioMode {
    /// The mode and the Preview as one read reports them. A Preview counts
    /// only while Studio Mode is known to be on.
    pub(crate) fn observed(enabled: Option<bool>, preview: Option<SceneName>) -> Self {
        match enabled {
            None => Self::Unknown,
            Some(false) => Self::Off,
            Some(true) => Self::On { preview },
        }
    }

    /// A newer report that Studio Mode turned on or off, such as a transport
    /// echo. The Preview stays only while the mode stays on.
    pub(crate) fn change(&mut self, enabled: bool) {
        if !(enabled && self.is_on()) {
            *self = Self::observed(Some(enabled), None);
        }
    }

    /// `None` while the mode is unknown.
    pub(crate) fn enabled(&self) -> Option<bool> {
        match self {
            Self::Unknown => None,
            Self::Off => Some(false),
            Self::On { .. } => Some(true),
        }
    }

    pub(crate) fn is_on(&self) -> bool {
        matches!(self, Self::On { .. })
    }

    pub(crate) fn preview(&self) -> Option<&SceneName> {
        match self {
            Self::On { preview } => preview.as_ref(),
            Self::Unknown | Self::Off => None,
        }
    }
}

/// How long the current scene transition runs. It exists only inside the
/// range OBS accepts, so the adapter translates it and never re-checks it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TransitionDuration(i64);

impl TransitionDuration {
    pub(crate) const MIN_MS: i64 = 50;
    pub(crate) const MAX_MS: i64 = 20_000;

    /// The nearest valid duration, for a control already bounded to this
    /// range or an observed duration outside it.
    pub(crate) fn clamped(ms: i64) -> Self {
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

    fn on(preview: &str) -> StudioMode {
        StudioMode::On {
            preview: Some(preview.into()),
        }
    }

    #[test]
    fn a_read_keeps_the_preview_only_when_studio_mode_is_on() {
        let read = |enabled| StudioMode::observed(enabled, Some("Next".into()));
        assert_eq!(read(None), StudioMode::Unknown);
        assert_eq!(read(Some(false)), StudioMode::Off);
        assert_eq!(read(Some(true)), on("Next"));
        assert_eq!(
            read(Some(true)).preview().map(SceneName::as_str),
            Some("Next")
        );
        for mode in [read(None), read(Some(false))] {
            assert_eq!(mode.preview(), None);
        }
    }

    #[test]
    fn a_mode_change_keeps_the_preview_only_while_studio_mode_stays_on() {
        let mut mode = on("Next");
        mode.change(true);
        assert_eq!(mode, on("Next"));
        mode.change(false);
        assert_eq!(mode, StudioMode::Off);
        mode.change(true);
        assert_eq!(mode, StudioMode::On { preview: None });
        let mut unknown = StudioMode::Unknown;
        unknown.change(true);
        assert_eq!(unknown, StudioMode::On { preview: None });
    }

    #[test]
    fn enabled_and_is_on_name_the_same_mode() {
        for (mode, enabled) in [
            (StudioMode::Unknown, None),
            (StudioMode::Off, Some(false)),
            (on("Next"), Some(true)),
        ] {
            assert_eq!(mode.enabled(), enabled);
            assert_eq!(mode.is_on(), enabled == Some(true));
        }
    }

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

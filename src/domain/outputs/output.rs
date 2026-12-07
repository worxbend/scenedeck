//! Streaming and recording output state.

use crate::domain::kernel::string_enum::string_enum;

string_enum! {
    /// Which of the two OBS outputs a status, command, or label is about.
    ///
    /// Stream and record are handled identically nearly everywhere apart from the
    /// state field they read, the status-bar slot they write, and the word in
    /// their label, so the difference travels as a value rather than being copied
    /// into pairs of near-identical functions.
    ///
    /// This lives in the domain because both the Live page and the main window
    /// need it. They previously each declared their own version — one spelling the
    /// second variant `Record`, the other `Recording` — and because neither could
    /// name the other's type, the label had to be passed between them as a bare
    /// string.
    pub(crate) enum OutputKind {
        /// The stream output.
        Stream => "stream",
        /// The recording output.
        Record => "record",
    }
}

/// OBS output lifecycle state normalized for UI display.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OutputRunState {
    /// Output is fully stopped.
    Inactive,
    /// OBS accepted a start command and is transitioning to active.
    Starting,
    /// Output is actively running.
    Active,
    /// OBS accepted a stop command and is shutting down the output.
    Stopping,
    /// Output is trying to reconnect after a transport failure.
    Reconnecting,
    /// Output is paused but still active.
    Paused,
    /// OBS returned a state SceneDeck does not yet classify.
    Unknown,
}

impl OutputRunState {
    pub(crate) const fn is_transitioning(self) -> bool {
        matches!(self, Self::Starting | Self::Stopping | Self::Reconnecting)
    }
}

/// Current state for one OBS output, such as streaming or recording.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OutputStatus {
    /// Whether OBS considers the output active.
    pub(crate) active: bool,
    /// More detailed lifecycle state.
    pub(crate) state: OutputRunState,
    /// Optional OBS-provided detail, such as a recording path.
    pub(crate) detail: Option<String>,
    /// OBS-reported output duration from a status read, never a file offset.
    /// Transport events and command fallbacks do not supply timing evidence.
    pub(crate) duration_ms: Option<u64>,
    /// A recording-file split. Applying it replaces `detail` and leaves the
    /// stored active flag, run state, and duration in place.
    pub(crate) path_only: bool,
}

impl Default for OutputStatus {
    fn default() -> Self {
        Self::inactive()
    }
}

impl OutputStatus {
    /// Build an output status with no extra detail.
    pub(crate) const fn new(active: bool, state: OutputRunState) -> Self {
        Self {
            active,
            state,
            detail: None,
            duration_ms: None,
            path_only: false,
        }
    }

    /// Whether the output runs or is changing state, so a disconnect would stop it.
    pub(crate) const fn is_running(&self) -> bool {
        self.active || self.state.is_transitioning()
    }

    /// The status to keep after a start or stop command failed.
    ///
    /// A changing state settles to what `active` says, and every other state
    /// stays. A failed command carries no timing evidence, so the duration goes.
    pub(crate) fn settled_after_failed_command(&self) -> Self {
        let state = match (self.active, self.state) {
            (true, state) if state.is_transitioning() => OutputRunState::Active,
            (false, state) if state.is_transitioning() => OutputRunState::Inactive,
            (_, state) => state,
        };
        Self {
            active: self.active,
            state,
            detail: self.detail.clone(),
            duration_ms: None,
            path_only: false,
        }
    }

    /// Compare operational state without treating a clock tick as a state change.
    pub(crate) fn same_run_state(&self, other: &Self) -> bool {
        self.active == other.active && self.state == other.state && self.detail == other.detail
    }

    /// Build an inactive output status with no extra detail.
    pub(crate) const fn inactive() -> Self {
        Self::new(false, OutputRunState::Inactive)
    }

    /// Build an active output status with no extra detail.
    pub(crate) const fn active() -> Self {
        Self::new(true, OutputRunState::Active)
    }

    /// Build an active output status with a detail string.
    pub(crate) fn active_with_detail(detail: impl Into<String>) -> Self {
        Self::active().with_detail(detail)
    }

    /// A new recording path that must not replace the stored run.
    pub(crate) fn path_update(detail: impl Into<String>) -> Self {
        Self {
            path_only: true,
            ..Self::active_with_detail(detail)
        }
    }

    /// This status when it is a full observation, or `stored` with this path.
    pub(crate) fn kept_over(self, stored: &Self) -> Self {
        if self.path_only {
            Self {
                detail: self.detail,
                path_only: false,
                ..stored.clone()
            }
        } else {
            self
        }
    }

    /// Whether applying this status changes the run, ignoring a path split.
    pub(crate) fn reports_run_change(&self, previous: &Self) -> bool {
        !self.path_only && !previous.same_run_state(self)
    }

    /// Attach a non-empty detail string, such as a completed recording path.
    pub(crate) fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Attach an optional detail string.
    pub(crate) fn with_optional_detail(mut self, detail: Option<String>) -> Self {
        self.detail = detail;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructors_build_common_output_states() {
        assert_eq!(OutputStatus::default(), OutputStatus::inactive());
        assert_eq!(OutputStatus::inactive().state, OutputRunState::Inactive);
        assert!(!OutputStatus::inactive().active);
        assert_eq!(OutputStatus::active().state, OutputRunState::Active);
        assert!(OutputStatus::active().active);
        assert_eq!(
            OutputStatus::active_with_detail("/tmp/live.mkv")
                .detail
                .as_deref(),
            Some("/tmp/live.mkv")
        );
    }

    #[test]
    fn detail_builders_attach_recording_paths() {
        let completed = OutputStatus::inactive().with_detail("/tmp/done.mkv");
        let active = OutputStatus::active().with_optional_detail(Some("/tmp/live.mkv".into()));

        assert_eq!(completed.detail.as_deref(), Some("/tmp/done.mkv"));
        assert_eq!(active.detail.as_deref(), Some("/tmp/live.mkv"));
    }

    #[test]
    fn active_or_changing_outputs_are_running() {
        assert!(OutputStatus::active().is_running());
        assert!(OutputStatus::new(false, OutputRunState::Stopping).is_running());
        assert!(!OutputStatus::inactive().is_running());
        assert!(!OutputStatus::new(false, OutputRunState::Unknown).is_running());
    }

    fn assert_non_transitioning(status: &OutputStatus) {
        assert!(
            !status.state.is_transitioning(),
            "expected non-transitioning status, got {:?}",
            status
        );
    }

    #[test]
    fn failed_output_command_fallback_status_maps_all_output_run_states() {
        let cases = [
            (false, OutputRunState::Inactive, OutputRunState::Inactive),
            (false, OutputRunState::Starting, OutputRunState::Inactive),
            (false, OutputRunState::Active, OutputRunState::Active),
            (false, OutputRunState::Stopping, OutputRunState::Inactive),
            (
                false,
                OutputRunState::Reconnecting,
                OutputRunState::Inactive,
            ),
            (false, OutputRunState::Paused, OutputRunState::Paused),
            (false, OutputRunState::Unknown, OutputRunState::Unknown),
            (true, OutputRunState::Inactive, OutputRunState::Inactive),
            (true, OutputRunState::Starting, OutputRunState::Active),
            (true, OutputRunState::Active, OutputRunState::Active),
            (true, OutputRunState::Stopping, OutputRunState::Active),
            (true, OutputRunState::Reconnecting, OutputRunState::Active),
            (true, OutputRunState::Paused, OutputRunState::Paused),
            (true, OutputRunState::Unknown, OutputRunState::Unknown),
        ];

        for (active, state, expected_state) in cases {
            let status = OutputStatus {
                duration_ms: Some(1_000),
                ..OutputStatus::new(active, state).with_detail("detail")
            };

            let fallback = status.settled_after_failed_command();

            assert_eq!(fallback.active, active);
            assert_eq!(fallback.state, expected_state);
            assert_eq!(fallback.detail.as_deref(), Some("detail"));
            assert_eq!(fallback.duration_ms, None);
            assert_non_transitioning(&fallback);
        }
    }

    #[test]
    fn failed_output_command_fallback_normalizes_transitioning_states_only() {
        for active in [false, true] {
            let expected_state = if active {
                OutputRunState::Active
            } else {
                OutputRunState::Inactive
            };

            for state in [
                OutputRunState::Starting,
                OutputRunState::Stopping,
                OutputRunState::Reconnecting,
            ] {
                let fallback = OutputStatus::new(active, state).settled_after_failed_command();

                assert_eq!(fallback.state, expected_state);
                assert_ne!(fallback.state, state);
                assert_non_transitioning(&fallback);
            }
        }
    }

    #[test]
    fn failed_output_command_fallback_preserves_unknown_and_paused_states() {
        for active in [false, true] {
            for state in [OutputRunState::Unknown, OutputRunState::Paused] {
                let fallback = OutputStatus::new(active, state).settled_after_failed_command();

                assert_eq!(fallback, OutputStatus::new(active, state));
                assert_non_transitioning(&fallback);
            }
        }
    }

    #[test]
    fn transition_states_are_identified() {
        assert!(OutputRunState::Starting.is_transitioning());
        assert!(OutputRunState::Stopping.is_transitioning());
        assert!(OutputRunState::Reconnecting.is_transitioning());
        assert!(!OutputRunState::Active.is_transitioning());
        assert!(!OutputRunState::Inactive.is_transitioning());
    }

    #[test]
    fn path_update_keeps_pause_and_duration() {
        let stored = OutputStatus {
            active: true,
            state: OutputRunState::Paused,
            detail: Some("/rec/part-1.mkv".into()),
            duration_ms: Some(42_000),
            path_only: false,
        };
        let update = OutputStatus::path_update("/rec/part-2.mkv");

        assert!(!update.reports_run_change(&stored));
        let next = update.kept_over(&stored);
        assert!(next.active);
        assert_eq!(next.state, OutputRunState::Paused);
        assert_eq!(next.duration_ms, Some(42_000));
        assert_eq!(next.detail.as_deref(), Some("/rec/part-2.mkv"));
        assert!(!next.path_only);
    }
}

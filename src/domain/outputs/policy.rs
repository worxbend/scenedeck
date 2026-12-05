//! When an output change or a disconnect waits for the operator to confirm it.

use super::output::{OutputKind, OutputRunState, OutputStatus};
use super::per_output::PerOutput;

/// What pressing an output's toggle asks OBS to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OutputAction {
    Start,
    Stop,
}

impl OutputAction {
    /// The action that toggles an output away from its current activity.
    pub(crate) const fn toggling(active: bool) -> Self {
        if active {
            Self::Stop
        } else {
            Self::Start
        }
    }
}

/// The actions on one output that the operator confirms before SceneDeck sends them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ConfirmedActions {
    pub(crate) start: bool,
    pub(crate) stop: bool,
}

impl ConfirmedActions {
    const fn includes(self, action: OutputAction) -> bool {
        match action {
            OutputAction::Start => self.start,
            OutputAction::Stop => self.stop,
        }
    }
}

/// The operator's confirmation preferences for both outputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct OutputSafety(PerOutput<ConfirmedActions>);

impl OutputSafety {
    pub(crate) const fn new(confirmed: PerOutput<ConfirmedActions>) -> Self {
        Self(confirmed)
    }

    /// Whether `action` on the `kind` output waits for the operator.
    pub(crate) const fn requires_confirmation(
        &self,
        kind: OutputKind,
        action: OutputAction,
    ) -> bool {
        self.0.get(kind).includes(action)
    }

    /// Whether a disconnect waits for the operator.
    ///
    /// An output whose state is unknown or changing always asks, because the
    /// disconnect may stop it; an active output asks when its stop does.
    pub(crate) fn requires_disconnect_confirmation(
        &self,
        stream: &OutputStatus,
        record: &OutputStatus,
    ) -> bool {
        let statuses = PerOutput::new(stream, record);
        OutputKind::ALL.into_iter().any(|kind| {
            let status = statuses.get(kind);
            status.state == OutputRunState::Unknown
                || status.state.is_transitioning()
                || (status.active && self.requires_confirmation(kind, OutputAction::Stop))
        })
    }
}

/// Whether disconnecting would stop a running stream or recording.
pub(crate) fn disconnect_stops_outputs(stream: &OutputStatus, record: &OutputStatus) -> bool {
    let statuses = PerOutput::new(stream, record);
    OutputKind::ALL
        .into_iter()
        .any(|kind| statuses.get(kind).is_running())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ASK_NOTHING: ConfirmedActions = ConfirmedActions {
        start: false,
        stop: false,
    };

    fn safety(stream: ConfirmedActions, record: ConfirmedActions) -> OutputSafety {
        OutputSafety::new(PerOutput::new(stream, record))
    }

    #[test]
    fn disconnect_confirmation_respects_stops_and_unknown_states() {
        let stop_only = ConfirmedActions {
            start: false,
            stop: true,
        };
        let quiet = safety(ASK_NOTHING, ASK_NOTHING);
        assert!(!quiet.requires_disconnect_confirmation(
            &OutputStatus::inactive(),
            &OutputStatus::inactive()
        ));
        assert!(!quiet
            .requires_disconnect_confirmation(&OutputStatus::active(), &OutputStatus::active()));
        let stream_stop = safety(stop_only, ASK_NOTHING);
        assert!(stream_stop
            .requires_disconnect_confirmation(&OutputStatus::active(), &OutputStatus::inactive()));
        assert!(!stream_stop
            .requires_disconnect_confirmation(&OutputStatus::inactive(), &OutputStatus::active()));
        let both_stops = safety(stop_only, stop_only);
        assert!(both_stops
            .requires_disconnect_confirmation(&OutputStatus::inactive(), &OutputStatus::active()));
        for state in [
            OutputRunState::Unknown,
            OutputRunState::Starting,
            OutputRunState::Stopping,
            OutputRunState::Reconnecting,
        ] {
            assert!(both_stops.requires_disconnect_confirmation(
                &OutputStatus::new(false, state),
                &OutputStatus::inactive()
            ));
        }
    }

    #[test]
    fn output_confirmation_honors_disabled_stop_preferences() {
        let safety = safety(ASK_NOTHING, ASK_NOTHING);

        assert!(!safety.requires_confirmation(OutputKind::Stream, OutputAction::Stop));
        assert!(!safety.requires_confirmation(OutputKind::Record, OutputAction::Stop));
    }

    #[test]
    fn output_confirmation_honors_enabled_start_preferences() {
        let ask_both = ConfirmedActions {
            start: true,
            stop: true,
        };
        let safety = safety(ask_both, ask_both);

        assert!(safety.requires_confirmation(OutputKind::Stream, OutputAction::Start));
        assert!(safety.requires_confirmation(OutputKind::Record, OutputAction::Start));
    }

    #[test]
    fn disconnect_stops_when_either_output_is_running() {
        let idle = OutputStatus::inactive();
        assert!(!disconnect_stops_outputs(&idle, &idle));
        assert!(disconnect_stops_outputs(&OutputStatus::active(), &idle));
        assert!(disconnect_stops_outputs(&idle, &OutputStatus::active()));
        assert!(disconnect_stops_outputs(
            &OutputStatus::new(false, OutputRunState::Starting),
            &idle
        ));
    }

    #[test]
    fn active_state_maps_to_output_action() {
        assert_eq!(OutputAction::toggling(false), OutputAction::Start);
        assert_eq!(OutputAction::toggling(true), OutputAction::Stop);
    }
}

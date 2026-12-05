//! Labels for the Outputs context: stream and record.

use crate::fl;

use super::LocalizedLabel;
use crate::domain::outputs::output::{OutputKind, OutputRunState};
use crate::domain::outputs::output_result::{OutputResultKind, OutputResultStatus};
use crate::domain::reporting::activity::ActivityOrigin;
use crate::infra::i18n::LANGUAGE_LOADER;

impl LocalizedLabel for OutputKind {
    fn label(&self) -> String {
        match self {
            Self::Stream => fl!(LANGUAGE_LOADER, "window-output-kind-stream"),
            Self::Record => fl!(LANGUAGE_LOADER, "window-output-kind-record"),
        }
    }
}

impl LocalizedLabel for OutputRunState {
    fn label(&self) -> String {
        match self {
            Self::Inactive => fl!(LANGUAGE_LOADER, "output-state-inactive"),
            Self::Starting => fl!(LANGUAGE_LOADER, "output-state-starting"),
            Self::Active => fl!(LANGUAGE_LOADER, "output-state-active"),
            Self::Stopping => fl!(LANGUAGE_LOADER, "output-state-stopping"),
            Self::Reconnecting => fl!(LANGUAGE_LOADER, "output-state-reconnecting"),
            Self::Paused => fl!(LANGUAGE_LOADER, "output-state-paused"),
            Self::Unknown => fl!(LANGUAGE_LOADER, "output-state-unknown"),
        }
    }
}

impl LocalizedLabel for OutputResultKind {
    fn label(&self) -> String {
        match self {
            Self::ReplaySave => fl!(LANGUAGE_LOADER, "control-replay-save"),
            Self::RecordingStop => fl!(LANGUAGE_LOADER, "output-results-record-stop"),
            Self::RecordingSplit => fl!(LANGUAGE_LOADER, "control-split"),
            Self::RecordingChapter => fl!(LANGUAGE_LOADER, "control-chapter"),
        }
    }
}

impl LocalizedLabel for OutputResultStatus {
    fn label(&self) -> String {
        match self {
            Self::Requested => ActivityOrigin::Requested.label(),
            Self::Acknowledged => fl!(LANGUAGE_LOADER, "output-results-acknowledged"),
            Self::Observed => ActivityOrigin::Observed.label(),
            Self::Failed => ActivityOrigin::Failed.label(),
            Self::Unconfirmed => fl!(LANGUAGE_LOADER, "output-results-unconfirmed"),
        }
    }
}

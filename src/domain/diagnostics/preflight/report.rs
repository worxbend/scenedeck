//! The outcome of one preflight evaluation.

use crate::domain::kernel::identity::SceneRef;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CheckStatus {
    Passed,
    Failed,
    Unknown,
    Skipped,
}

/// One required scene and the check that judged it. The scene travels with
/// the status, so a caller cannot pair them by position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SceneCheck {
    pub(crate) scene: SceneRef,
    pub(crate) status: CheckStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PreflightReport {
    pub(crate) collection: CheckStatus,
    pub(crate) scenes: Vec<SceneCheck>,
    pub(crate) microphone: MicrophoneChecks,
    pub(crate) microphone_name: Option<String>,
    pub(crate) disk: CheckStatus,
}

/// The planned microphone's checks, in the order each one gates the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MicrophoneChecks {
    pub(crate) present: CheckStatus,
    pub(crate) unmuted: CheckStatus,
    /// Recent post-fader signal.
    pub(crate) signal: CheckStatus,
}

impl MicrophoneChecks {
    pub(crate) const fn uniform(status: CheckStatus) -> Self {
        Self {
            present: status,
            unmuted: status,
            signal: status,
        }
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &CheckStatus> {
        [&self.present, &self.unmuted, &self.signal].into_iter()
    }
}

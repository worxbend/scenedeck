//! The outcome of one preflight evaluation.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CheckStatus {
    Passed,
    Failed,
    Unknown,
    Skipped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PreflightReport {
    pub collection: CheckStatus,
    pub scenes: Vec<CheckStatus>,
    pub microphone: MicrophoneChecks,
    pub microphone_name: Option<String>,
    pub disk: CheckStatus,
}

/// The planned microphone's checks, in the order each one gates the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MicrophoneChecks {
    pub present: CheckStatus,
    pub unmuted: CheckStatus,
    /// Recent post-fader signal.
    pub signal: CheckStatus,
}

impl MicrophoneChecks {
    pub const fn uniform(status: CheckStatus) -> Self {
        Self {
            present: status,
            unmuted: status,
            signal: status,
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &CheckStatus> {
        [&self.present, &self.unmuted, &self.signal].into_iter()
    }
}

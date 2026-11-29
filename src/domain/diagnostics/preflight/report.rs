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
    /// Presence, unmuted, then recent post-fader signal.
    pub microphone: [CheckStatus; 3],
    pub microphone_name: Option<String>,
    pub disk: CheckStatus,
}

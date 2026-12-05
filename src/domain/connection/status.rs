//! OBS WebSocket connection status of the current session.

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ObsStatus {
    Disconnected,
    Connecting,
    Connected { obs_version: String },
    Error(String),
}

impl ObsStatus {
    pub(crate) const fn is_connected(&self) -> bool {
        matches!(self, Self::Connected { .. })
    }
}

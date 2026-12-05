//! OBS server metadata reported once per session.

use super::capabilities::ObsCapabilities;
use super::id::ConnectionId;

/// What a connected OBS reported about itself, bound to the session that
/// asked.
#[derive(Debug, Clone)]
pub struct ConnectionInfo {
    pub connection_id: ConnectionId,
    pub endpoint: String,
    pub obs_version: String,
    pub websocket_version: String,
    pub capabilities: ObsCapabilities,
    pub supported_image_formats: Vec<String>,
}

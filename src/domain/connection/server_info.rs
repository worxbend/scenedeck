//! OBS server metadata reported once per session.

use super::capabilities::ObsCapabilities;
use super::id::ConnectionId;

/// What a connected OBS reported about itself, bound to the session that
/// asked.
#[derive(Debug, Clone)]
pub(crate) struct ConnectionInfo {
    pub(crate) connection_id: ConnectionId,
    pub(crate) endpoint: String,
    pub(crate) obs_version: String,
    pub(crate) websocket_version: String,
    pub(crate) capabilities: ObsCapabilities,
    pub(crate) supported_image_formats: Vec<String>,
}

//! Session version metadata into connection info.

use obws::responses::general::Version;

use crate::domain::connection::endpoint::EndpointKey;
use crate::domain::connection::id::ConnectionId;
use crate::domain::connection::server_info::ConnectionInfo;

/// Convert OBS version metadata into the connection info of the session
/// that asked `endpoint` for it on behalf of `connection_id`.
pub(in crate::obs) fn map_version(
    v: &Version,
    endpoint: EndpointKey,
    connection_id: ConnectionId,
) -> ConnectionInfo {
    ConnectionInfo {
        connection_id,
        endpoint: endpoint.into(),
        obs_version: v.obs_studio_version.to_string(),
        websocket_version: v.obs_web_socket_version.to_string(),
        capabilities: super::capabilities::map_capabilities(&v.available_requests),
        supported_image_formats: v.supported_image_formats.clone(),
    }
}

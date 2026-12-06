//! Session version metadata and the named profile and collection lists.

use obws::responses::general::Version;
use obws::responses::profiles::Profiles;
use obws::responses::scene_collections::SceneCollections;

use crate::domain::connection::endpoint::EndpointKey;
use crate::domain::connection::id::ConnectionId;
use crate::domain::connection::obs_lists::{CollectionList, ObsNamedList, ProfileList};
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

/// The profiles OBS listed, in its order, and the one it reported current.
pub(in crate::obs) fn map_profiles(list: Profiles) -> ProfileList {
    map_named_list(list.profiles, list.current)
}

/// The scene collections OBS listed, in its order, and the one it reported current.
pub(in crate::obs) fn map_scene_collections(list: SceneCollections) -> CollectionList {
    map_named_list(list.collections, list.current)
}

fn map_named_list<N: From<String>>(items: Vec<String>, current: String) -> ObsNamedList<N> {
    ObsNamedList::reported(items, current)
}

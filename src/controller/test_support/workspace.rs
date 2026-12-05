//! Workspace requests bound to a loopback client.

use crate::domain::kernel::scope::ProductionScope;
use crate::domain::test_support::revision::generation;
use crate::domain::workspace::request::WorkspaceRequest;
use crate::obs::client::ObsClient;

/// The `Show` collection on `client`'s endpoint.
pub(crate) fn binding(client: &ObsClient) -> ProductionScope {
    ProductionScope {
        endpoint: client.endpoint().into(),
        collection: "Show".into(),
    }
}

/// A first-epoch request for the `Text` input, without sources or a
/// screenshot.
pub(crate) fn request(client: &ObsClient) -> WorkspaceRequest {
    WorkspaceRequest {
        operator_reads: Vec::new(),
        target_uuid: None,
        epoch: generation(1),
        sequence: generation(1),
        scope: binding(client),
        scene: None,
        input: Some("Text".into()),
        include_sources: false,
        screenshot: false,
        result_id: None,
    }
}

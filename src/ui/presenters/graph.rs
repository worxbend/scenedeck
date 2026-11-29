//! Scene graph topology notices, and edge status icons and classes.
//!
//! The Graph and Doctor pages both read the scene topology, so they show the
//! same notice while it is not ready. The Graph page shows each edge's status
//! on its row and in the summary chips, so both use the same icon and class.

use i18n_embed_fl::fl;

use crate::controller::state::TopologyStatus;
use crate::domain::program::graph::EdgeStatus;
use crate::infra::i18n::LANGUAGE_LOADER;

/// Title and description shown instead of the topology until it is ready.
///
/// No diagnostic or empty-success presentation is valid until Ready.
pub(crate) fn topology_notice(status: &TopologyStatus) -> Option<(String, String)> {
    match status {
        TopologyStatus::Missing => Some((
            fl!(LANGUAGE_LOADER, "topology-missing-title"),
            fl!(LANGUAGE_LOADER, "topology-missing-description"),
        )),
        TopologyStatus::Loading => Some((
            fl!(LANGUAGE_LOADER, "topology-loading-title"),
            fl!(LANGUAGE_LOADER, "topology-loading-description"),
        )),
        TopologyStatus::Failed(error) => Some((
            fl!(LANGUAGE_LOADER, "topology-failed-title"),
            fl!(
                LANGUAGE_LOADER,
                "topology-failed-description",
                error = error.clone()
            ),
        )),
        TopologyStatus::Ready => None,
    }
}

/// Symbolic icon name for displaying `status`.
pub(crate) const fn edge_status_icon_name(status: EdgeStatus) -> &'static str {
    match status {
        EdgeStatus::Ok => "object-select-symbolic",
        EdgeStatus::Warning => "dialog-warning-symbolic",
        EdgeStatus::Forbidden => "dialog-error-symbolic",
    }
}

/// CSS class used to colour the status icon and summary text.
pub(crate) const fn edge_status_css_class(status: EdgeStatus) -> &'static str {
    match status {
        EdgeStatus::Ok => "diag-ok",
        EdgeStatus::Warning => "diag-warning",
        EdgeStatus::Forbidden => "diag-error",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_ready_topology_has_no_notice() {
        for status in [
            TopologyStatus::Missing,
            TopologyStatus::Loading,
            TopologyStatus::Failed("Incomplete scan".into()),
        ] {
            assert!(topology_notice(&status).is_some(), "{status:?}");
        }
        assert_eq!(topology_notice(&TopologyStatus::Ready), None);
    }

    #[test]
    fn a_failed_topology_notice_names_the_error() {
        let (title, description) =
            topology_notice(&TopologyStatus::Failed("Group could not be read".into()))
                .expect("a failed topology has a notice");

        assert_eq!(title, "Scene topology could not be read");
        assert!(description.contains("Group could not be read"));
    }
}

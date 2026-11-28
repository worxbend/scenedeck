//! Scene graph edge status icons and classes.
//!
//! The Graph page shows each edge's status on its row and in the summary
//! chips, so both use these.

use crate::domain::graph::EdgeStatus;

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

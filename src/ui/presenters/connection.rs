//! Connection status classes.
//!
//! The sidebar status line and the status bar colour themselves by connection
//! state, so they share these classes.

use crate::domain::connection::status::ObsStatus;

/// Every CSS class [`connection_css_class`] can return, one row per
/// [`ObsStatus`] variant.
///
/// Widgets that colour themselves by connection state clear all of these
/// before adding the current one. [`connection_css_class`] only picks a row
/// from this table, so a class the widgets never clear cannot exist.
pub(crate) const CONNECTION_CSS_CLASSES: [&str; 4] = [
    "obs-disconnected",
    "obs-connecting",
    "obs-connected",
    "obs-error",
];

/// The CSS class that colours a widget for `status`.
pub(crate) fn connection_css_class(status: &ObsStatus) -> &'static str {
    let row = match status {
        ObsStatus::Disconnected => 0,
        ObsStatus::Connecting => 1,
        ObsStatus::Connected { .. } => 2,
        ObsStatus::Error(_) => 3,
    };
    CONNECTION_CSS_CLASSES[row]
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn each_connection_status_has_its_own_class() {
        let classes: HashSet<_> = [
            ObsStatus::Disconnected,
            ObsStatus::Connecting,
            ObsStatus::Connected {
                obs_version: String::new(),
            },
            ObsStatus::Error(String::new()),
        ]
        .iter()
        .map(connection_css_class)
        .collect();

        assert_eq!(classes.len(), CONNECTION_CSS_CLASSES.len());
    }
}

//! Connection status classes.
//!
//! The sidebar status line and the status bar colour themselves by connection
//! state, so they share these classes.

use crate::domain::connection::status::ObsStatus;

/// Every CSS class [`connection_css_class`] can return.
///
/// Widgets that colour themselves by connection state clear all of these
/// before adding the current one, so the list has to stay in step with
/// [`connection_css_class`].
pub(crate) const CONNECTION_CSS_CLASSES: &[&str] = &[
    "obs-connected",
    "obs-disconnected",
    "obs-connecting",
    "obs-error",
];

/// The CSS class that colours a widget for `status`.
pub(crate) fn connection_css_class(status: &ObsStatus) -> &'static str {
    match status {
        ObsStatus::Disconnected => "obs-disconnected",
        ObsStatus::Connecting => "obs-connecting",
        ObsStatus::Connected { .. } => "obs-connected",
        ObsStatus::Error(_) => "obs-error",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_connection_css_class_is_cleared_before_replacement() {
        for status in [
            ObsStatus::Connecting,
            ObsStatus::Connected {
                obs_version: String::new(),
            },
            ObsStatus::Disconnected,
            ObsStatus::Error(String::new()),
        ] {
            assert!(
                CONNECTION_CSS_CLASSES.contains(&connection_css_class(&status)),
                "{:?} uses a class the widgets never clear",
                status
            );
        }
    }
}

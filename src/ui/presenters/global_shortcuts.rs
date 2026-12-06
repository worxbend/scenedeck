//! Sentences for a desktop-portal shortcut registration that did not finish.
//!
//! The portal keeps the cause. This module chooses the sentence the operator
//! reads, including when the cause is a glib error that belongs in the log.

use crate::fl;
use crate::infra::i18n::LANGUAGE_LOADER;
use crate::ui::PortalError;

pub(crate) fn portal_error_text(error: &PortalError) -> String {
    match error {
        PortalError::BusAddress => fl!(LANGUAGE_LOADER, "portal-bus-address"),
        PortalError::Connect(error) => {
            tracing::debug!(%error, "desktop portal connection failed");
            fl!(LANGUAGE_LOADER, "portal-connect-failed")
        }
        PortalError::Call(error) => {
            tracing::debug!(%error, "desktop portal request failed");
            fl!(LANGUAGE_LOADER, "portal-request-failed")
        }
        PortalError::Unavailable => fl!(LANGUAGE_LOADER, "portal-unavailable"),
        PortalError::NoOwner => fl!(LANGUAGE_LOADER, "portal-no-owner"),
        PortalError::NoUniqueName => fl!(LANGUAGE_LOADER, "portal-no-unique-name"),
        PortalError::InvalidRequestHandle => fl!(LANGUAGE_LOADER, "portal-invalid-request-handle"),
        PortalError::UnexpectedRequestPath => {
            fl!(LANGUAGE_LOADER, "portal-unexpected-request-path")
        }
        PortalError::RequestTimedOut => fl!(LANGUAGE_LOADER, "portal-request-timed-out"),
        PortalError::RequestClosed => fl!(LANGUAGE_LOADER, "portal-request-closed"),
        PortalError::InvalidResponse => fl!(LANGUAGE_LOADER, "portal-invalid-response"),
        PortalError::Cancelled => fl!(LANGUAGE_LOADER, "portal-request-cancelled"),
        PortalError::Refused => fl!(LANGUAGE_LOADER, "portal-request-refused"),
        PortalError::UnexpectedSessionPath => {
            fl!(LANGUAGE_LOADER, "portal-unexpected-session-path")
        }
        PortalError::InvalidBoundShortcuts => {
            fl!(LANGUAGE_LOADER, "portal-invalid-bound-shortcuts")
        }
        PortalError::InvalidPath => fl!(LANGUAGE_LOADER, "portal-invalid-path"),
        PortalError::ConnectionTimedOut => fl!(LANGUAGE_LOADER, "portal-connection-timed-out"),
    }
}

impl std::fmt::Display for PortalError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&portal_error_text(self))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portal_errors_keep_fixed_english_and_hide_glib_text() {
        let cases = [
            (PortalError::BusAddress, "Session bus address lookup failed"),
            (
                PortalError::Unavailable,
                "GlobalShortcuts portal is unavailable",
            ),
            (PortalError::NoOwner, "Portal has no owner"),
            (PortalError::NoUniqueName, "Bus has no unique name"),
            (PortalError::InvalidRequestHandle, "Invalid request handle"),
            (
                PortalError::UnexpectedRequestPath,
                "Unexpected portal request path",
            ),
            (PortalError::RequestTimedOut, "Portal request timed out"),
            (PortalError::RequestClosed, "Portal request closed"),
            (PortalError::InvalidResponse, "Invalid portal response"),
            (PortalError::Cancelled, "Portal request cancelled"),
            (PortalError::Refused, "Portal request refused"),
            (
                PortalError::UnexpectedSessionPath,
                "Unexpected portal session path",
            ),
            (
                PortalError::InvalidBoundShortcuts,
                "Invalid bound shortcuts",
            ),
            (PortalError::InvalidPath, "Invalid portal object path"),
            (
                PortalError::ConnectionTimedOut,
                "Portal connection timed out",
            ),
        ];
        for (error, english) in cases {
            assert_eq!(portal_error_text(&error), english, "{error:?}");
        }
        let raw = "raw glib detail";
        let connect = PortalError::Connect(glib::Error::new(glib::FileError::Noent, raw));
        let call = PortalError::Call(glib::Error::new(glib::FileError::Noent, raw));
        assert_eq!(
            portal_error_text(&connect),
            "Desktop portal connection failed"
        );
        assert_eq!(portal_error_text(&call), "Desktop portal request failed");
        assert!(!portal_error_text(&connect).contains(raw));
        assert!(!format!("{call}").contains(raw));
    }
}

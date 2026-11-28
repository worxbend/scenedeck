//! Page names and icons in the window shell.
//!
//! The content stack, the sidebar and the tests that drive the window all
//! address a page by the same stack child name.

use crate::controller::state::Page;

/// Stable `gtk4::Stack` child name for `page`.
pub(crate) const fn page_id(page: Page) -> &'static str {
    match page {
        Page::Live => "live",
        Page::Sources => "sources",
        Page::Mixer => "mixer",
        Page::Graph => "graph",
        Page::Inventory => "inventory",
        Page::Doctor => "doctor",
        Page::Settings => "settings",
        Page::Help => "help",
        Page::Stats => "stats",
    }
}

/// Symbolic icon name for `page`'s sidebar row.
pub(crate) const fn page_icon_name(page: Page) -> &'static str {
    match page {
        Page::Live => "media-record-symbolic",
        Page::Sources => "document-properties-symbolic",
        Page::Mixer => "audio-volume-high-symbolic",
        Page::Graph => "view-grid-symbolic",
        Page::Inventory => "view-list-symbolic",
        Page::Doctor => "emblem-default-symbolic",
        Page::Settings => "preferences-system-symbolic",
        Page::Help => "help-browser-symbolic",
        Page::Stats => "power-profile-performance-symbolic",
    }
}

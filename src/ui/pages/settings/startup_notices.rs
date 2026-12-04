//! Load problems found at startup, shown once at the top of Settings.

use crate::ui::markup;
use adw::{prelude::*, PreferencesGroup};

/// One warning row per notice, or `None` when startup found nothing to report.
pub(super) fn group(notices: &[String]) -> Option<PreferencesGroup> {
    if notices.is_empty() {
        return None;
    }
    let group = markup::untitled_group();
    for notice in notices {
        // GObject builder property order may set title before use-markup.
        let row = markup::plain_action_row().build();
        row.set_title(notice);
        super::with_icon(&row, "dialog-warning-symbolic");
        group.add(&row);
    }
    Some(group)
}

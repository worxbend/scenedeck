//! The Pango markup boundary for text SceneDeck does not author.
//!
//! OBS scene names, OBS error messages and network errors can contain `<`
//! or `&`. `AdwToast:title` (libadwaita 1.4 and later),
//! `AdwStatusPage:description`, `AdwPreferencesGroup` titles and
//! descriptions, and `AdwPreferencesRow` titles and subtitles parse their
//! text as Pango markup, so such text either fails to parse and blanks the
//! widget, or renders as markup someone else wrote. Toasts, preferences rows
//! and preferences groups are built here; `architecture_tests` keeps every
//! other module from building one directly.
//!
//! Row helpers return builders with markup already off, so callers keep
//! chaining. Group helpers return built groups: a group cannot turn markup
//! off, so its text is escaped here and never set by a caller.

use adw::builders::{
    ActionRowBuilder, ComboRowBuilder, EntryRowBuilder, ExpanderRowBuilder,
    PasswordEntryRowBuilder, SwitchRowBuilder,
};
use adw::prelude::*;

/// `text` escaped so a Pango markup property shows it as typed.
pub(crate) fn escape(text: &str) -> glib::GString {
    glib::markup_escape_text(text)
}

/// A toast that shows `title` as typed, never as markup.
pub(crate) fn plain_toast(title: &str) -> adw::Toast {
    adw::Toast::builder().title(title).use_markup(false).build()
}

/// A preferences group with no title or description.
pub(crate) fn untitled_group() -> adw::PreferencesGroup {
    adw::PreferencesGroup::new()
}

/// A preferences group whose `title` shows as typed, never as markup.
///
/// `AdwPreferencesGroup` has no `use-markup` switch: its title label always
/// parses markup, so the title is escaped instead.
pub(crate) fn literal_group(title: &str) -> adw::PreferencesGroup {
    adw::PreferencesGroup::builder()
        .title(escape(title))
        .build()
}

/// A preferences group whose `title` and `description` show as typed.
pub(crate) fn literal_described_group(title: &str, description: &str) -> adw::PreferencesGroup {
    adw::PreferencesGroup::builder()
        .title(escape(title))
        .description(escape(description))
        .build()
}

/// Replaces `group`'s description with `description`, shown as typed.
pub(crate) fn set_literal_description(group: &adw::PreferencesGroup, description: &str) {
    group.set_description(Some(&escape(description)));
}

/// An action row builder whose title and subtitle show as typed.
pub(crate) fn plain_action_row() -> ActionRowBuilder {
    adw::ActionRow::builder().use_markup(false)
}

/// A combo row builder whose title and subtitle show as typed.
pub(crate) fn plain_combo_row() -> ComboRowBuilder {
    adw::ComboRow::builder().use_markup(false)
}

/// An entry row builder whose title shows as typed.
pub(crate) fn plain_entry_row() -> EntryRowBuilder {
    adw::EntryRow::builder().use_markup(false)
}

/// An expander row builder whose title and subtitle show as typed.
pub(crate) fn plain_expander_row() -> ExpanderRowBuilder {
    adw::ExpanderRow::builder().use_markup(false)
}

/// A password entry row builder whose title shows as typed.
pub(crate) fn plain_password_entry_row() -> PasswordEntryRowBuilder {
    adw::PasswordEntryRow::builder().use_markup(false)
}

/// A switch row builder whose title and subtitle show as typed.
pub(crate) fn plain_switch_row() -> SwitchRowBuilder {
    adw::SwitchRow::builder().use_markup(false)
}

/// A spin row over `min..=max` in `step` increments whose title and subtitle
/// show as typed.
pub(crate) fn plain_spin_row(min: f64, max: f64, step: f64) -> adw::SpinRow {
    let row = adw::SpinRow::with_range(min, max, step);
    row.set_use_markup(false);
    row
}

#[cfg(test)]
mod tests {
    use super::*;

    const OBS_TEXT: &str = "<b>x</b> & y";

    #[test]
    fn escape_turns_markup_characters_into_entities() {
        assert_eq!(escape(OBS_TEXT), "&lt;b&gt;x&lt;/b&gt; &amp; y");
    }

    #[test]
    fn escape_round_trips_through_the_pango_parser() {
        let (_, parsed, _) =
            gtk4::pango::parse_markup(&escape(OBS_TEXT), '\0').expect("escaped text is markup");

        assert_eq!(parsed, OBS_TEXT);
    }

    /// Whether `widget` holds a label that renders exactly `text`.
    fn shows_label(widget: &impl IsA<gtk4::Widget>, text: &str) -> bool {
        crate::ui::test_support::find_where(widget.upcast_ref(), |widget| {
            widget
                .downcast_ref::<gtk4::Label>()
                .is_some_and(|label| label.text() == text)
        })
        .is_some()
    }

    #[test]
    #[ignore = "requires a native GTK display"]
    fn native_literal_group_renders_its_title_literally() {
        crate::ui::native_test!(|| {
            let group = literal_group(OBS_TEXT);

            assert!(shows_label(&group, OBS_TEXT));
        });
    }

    #[test]
    #[ignore = "requires a native GTK display"]
    fn native_literal_described_group_renders_its_description_literally() {
        crate::ui::native_test!(|| {
            let group = literal_described_group("Title", OBS_TEXT);

            assert!(shows_label(&group, OBS_TEXT));
        });
    }

    #[test]
    #[ignore = "requires a native GTK display"]
    fn native_set_literal_description_renders_the_new_description_literally() {
        crate::ui::native_test!(|| {
            let group = literal_described_group("Title", "Before");

            set_literal_description(&group, OBS_TEXT);

            assert!(shows_label(&group, OBS_TEXT));
        });
    }

    #[test]
    #[ignore = "requires a native GTK display"]
    fn native_plain_action_row_renders_title_and_subtitle_literally() {
        crate::ui::native_test!(|| {
            const SUBTITLE: &str = "Q&A <i>live</i>";
            let row = plain_action_row()
                .title(OBS_TEXT)
                .subtitle(SUBTITLE)
                .build();

            assert!(shows_label(&row, OBS_TEXT));
            assert!(shows_label(&row, SUBTITLE));
        });
    }

    #[test]
    #[ignore = "requires a native GTK display"]
    fn native_every_plain_row_builder_turns_markup_off() {
        crate::ui::native_test!(|| {
            let rows: [(&str, adw::PreferencesRow); 7] = [
                ("action", plain_action_row().build().upcast()),
                ("combo", plain_combo_row().build().upcast()),
                ("entry", plain_entry_row().build().upcast()),
                ("expander", plain_expander_row().build().upcast()),
                ("password", plain_password_entry_row().build().upcast()),
                ("switch", plain_switch_row().build().upcast()),
                ("spin", plain_spin_row(0.0, 1.0, 1.0).upcast()),
            ];

            for (kind, row) in rows {
                assert!(!row.uses_markup(), "the {kind} row parses markup");
            }
        });
    }

    #[test]
    #[ignore = "requires a native GTK display"]
    fn native_plain_toast_keeps_its_title_literal() {
        crate::ui::native_test!(|| {
            let toast = plain_toast(OBS_TEXT);

            assert!(!toast.uses_markup());
            assert_eq!(toast.title().as_deref(), Some(OBS_TEXT));
        });
    }
}

//! Localized text for domain values.
//!
//! The domain returns values; this module turns them into the words an
//! operator reads, in the active locale. The controller writes some of these
//! words into the activity log and session reports, and the controller may not
//! depend on `src/ui/`, so the labels live here rather than in a GTK presenter.
//! It depends on `src/domain/`, `infra::i18n` and `infra::error`, and builds no widgets.

pub(crate) mod appearance;
pub(crate) mod audio;
pub(crate) mod config_notice;
pub(crate) mod curation;
pub(crate) mod diagnostics;
pub(crate) mod error;
pub(crate) mod hotkey;
pub(crate) mod operating;
pub(crate) mod outputs;
pub(crate) mod program;
pub(crate) mod reporting;
pub(crate) mod session;
pub(crate) mod time;

/// A domain value's name in the active locale.
///
/// Callers import the trait to call `value.label()`, so a module that shows
/// localized text says so in its imports, and the architecture tests can see
/// that nothing below this layer does.
pub(crate) trait LocalizedLabel {
    /// The value's name in the active locale.
    fn label(&self) -> String;
}

#[cfg(test)]
mod tests;

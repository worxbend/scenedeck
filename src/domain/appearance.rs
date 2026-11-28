//! Appearance preferences that are independent from GTK widgets.

pub(crate) mod language;
pub(crate) mod motion;
pub(crate) mod preference;
pub(crate) mod theme;

// Paths from before the appearance directory. P4-T13 moves the remaining
// callers to the child paths and deletes these.
pub use language::Language;
pub use motion::MotionLevel;
pub use preference::ThemePreference;
pub use theme::{ThemeId, ThemeMode};

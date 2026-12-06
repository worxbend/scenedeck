//! Presenters: how GTK surfaces show domain values.
//!
//! A presenter turns domain values into the exact text, icon name, style
//! class or chart position a widget shows, so those tokens stay out of the
//! domain. It builds no widgets and reads no `AppState`, so every surface that
//! shows the same value renders it the same way, and tests need no display.

pub(crate) mod audio;
pub(crate) mod connection;
pub(crate) mod diagnostics;
pub(crate) mod global_shortcuts;
pub(crate) mod graph;
pub(crate) mod icons;
pub(crate) mod output_status;
pub(crate) mod page;
pub(crate) mod save_error;
pub(crate) mod stats_chart;

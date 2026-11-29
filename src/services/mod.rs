//! Pure application services: stateful decision helpers over domain values.
//!
//! Volume-meter ballistics, fader debouncing and scene-hotkey resolution live
//! here. A rule that reads only one domain type belongs on that type instead,
//! and a rule of one bounded context belongs in that context under
//! `src/domain/`. Services never touch GTK, storage, the OBS adapter or
//! localized text.

pub(crate) mod audio_debounce;
pub(crate) mod hotkey_service;
pub(crate) mod meter_service;

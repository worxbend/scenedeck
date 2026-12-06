//! Maps obws response types to our domain types.
//!
//! All OBS-specific types stop here.  Nothing above this module imports from `obws`.

mod audio;
mod capabilities;
mod event;
mod outputs;
mod program;
mod session;
mod sources;
mod stats;

#[cfg(test)]
mod event_tests;
#[cfg(test)]
mod tests;

// Visible inside `obs` only. `pub(super)` stops at this module and cannot be re-exported.
pub(in crate::obs) use event::map_event;
pub(in crate::obs) use outputs::{map_record_status, map_stream_status};
pub(in crate::obs) use program::{map_current_transition, map_scenes};
pub(in crate::obs) use session::map_version;
pub(in crate::obs) use sources::{
    is_media_kind, is_text_kind, map_media_cursor, map_media_state, map_source_filter,
};
pub(in crate::obs) use stats::{configured_fps, map_stats, map_stream_health};

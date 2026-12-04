//! Deadlines and capacities that bound controller work.
//!
//! Several components share these limits, so each lives here once instead of
//! in whichever module first needed it.

use std::time::Duration;

/// How long one OBS request may take before the controller gives up on it.
pub(crate) const REQUEST_BUDGET: Duration = Duration::from_secs(10);
/// How long one scene thumbnail capture may take before it times out.
pub(crate) const THUMBNAIL_BUDGET: Duration = Duration::from_secs(2);

/// Operations one session journals at once; completed ones make room.
pub(crate) const JOURNAL_CAPACITY: usize = 64;
/// Retired sessions the audit keeps, in the queue and in the UI history.
pub(crate) const TERMINAL_HISTORY: usize = 32;
/// Optional commands one session runs at once; reserved work bypasses it.
pub(crate) const TASK_CAPACITY: usize = 64;
/// Audio workers running at once, one per input audio setting. A worker
/// keeps its place until its task ends, even after a cancel; a command for
/// another setting past this cap is refused, not queued.
pub(crate) const AUDIO_TASK_CAPACITY: usize = 16;

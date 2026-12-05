//! Operator notes with separate local session time and observed OBS output time.

use crate::domain::kernel::label::LabelPolicy;
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Timing evidence captured with a bookmark. Never an encoded-file offset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum RecordingTime {
    Unavailable,
    Inactive,
    Observed {
        duration_ms: u64,
        paused: bool,
        age_ms: u64,
    },
}

/// An explicitly created local note; carries its original production context.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Bookmark {
    pub(crate) id: u64,
    pub(crate) name: String,
    pub(crate) created_unix_ms: u64,
    pub(crate) session_id: u64,
    pub(crate) session_started_unix_ms: u64,
    pub(crate) session_elapsed_ms: u64,
    pub(crate) connection_id: String,
    pub(crate) endpoint: String,
    pub(crate) collection: Option<String>,
    pub(crate) scene: Option<String>,
    pub(crate) recording: RecordingTime,
}

pub(crate) const BOOKMARK_LIMIT: usize = 2_000;
/// Notes forgive stray whitespace around the typed name and store it trimmed.
pub(crate) const NAME_POLICY: LabelPolicy = LabelPolicy::Trimmed { max_chars: 120 };
/// An older recording observation no longer says where the recording is.
pub(crate) const RECORDING_SAMPLE_MAX_AGE: Duration = Duration::from_secs(5);

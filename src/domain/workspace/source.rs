//! The operating view's source inventory: scene items, the inspected source's
//! detail, and how long an observation may steer a control.

use std::time::{Duration, Instant};

use crate::domain::audio::settings::AudioSettings;
use crate::domain::kernel::identity::{InputName, SceneName};
use crate::domain::program::studio::StudioState;

/// How long an observed control value may steer a toggle or a scene action.
pub const CONTROL_FRESHNESS: Duration = Duration::from_secs(30);

/// Whether a value observed at `observed_at` may still steer a control at
/// `now`. Ages compare in whole seconds, so up to 30.999 s still counts as
/// fresh; a `now` before the observation counts as age zero.
pub fn is_fresh(observed_at: Instant, now: Instant) -> bool {
    now.saturating_duration_since(observed_at).as_secs() <= CONTROL_FRESHNESS.as_secs()
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ControlSnapshot {
    /// Complete membership from the same GetSceneList used for Studio state.
    pub scenes: Vec<crate::domain::program::scene::Scene>,
    pub scene: Option<SceneName>,
    pub items: Vec<SourceItem>,
    pub warnings: Vec<InventoryReadWarning>,
    pub studio: StudioState,
    pub replay_active: Option<bool>,
    pub last_replay_path: Option<String>,
    pub virtual_camera_active: Option<bool>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SourceItem {
    pub owner: SceneName,
    pub item_id: i64,
    pub input: String,
    pub input_uuid: String,
    pub kind: Option<String>,
    pub path: Vec<SceneName>,
    pub enabled: bool,
    pub ancestor_enabled: bool,
    pub is_group: bool,
    pub is_scene: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SourceDetail {
    pub input: InputName,
    pub kind: String,
    pub filters: Vec<SourceFilter>,
    pub media: Option<MediaStatus>,
    pub audio: Option<AudioSettings>,
    pub muted: Option<bool>,
    pub volume_db: Option<f64>,
    /// Present only when the source kind has a text-editing contract; the OBS
    /// adapter decides which kinds do.
    pub text: Option<String>,
    pub text_from_file: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SourceFilter {
    pub name: String,
    pub kind: String,
    pub enabled: bool,
}
#[derive(Debug, Clone, PartialEq)]
pub struct MediaStatus {
    pub state: MediaState,
    pub duration_ms: Option<i64>,
    pub cursor_ms: Option<i64>,
}
/// A partial source inventory read. `detail` fields carry raw OBS error text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InventoryReadWarning {
    IdentityLookup {
        detail: String,
    },
    InventoryTruncated,
    ContainerUnavailable {
        path: String,
        detail: String,
    },
    VisibilityUnavailable {
        owner: String,
        item: String,
        detail: String,
    },
    RecursionStopped {
        path: String,
    },
    UsagePartial {
        scenes: usize,
        items: usize,
    },
    Omitted(usize),
    /// One sub-read failed; the rest of the workspace is still valid.
    ReadFailed {
        detail: String,
    },
}

/// OBS media-source playback state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaState {
    None,
    Playing,
    Opening,
    Buffering,
    Paused,
    Stopped,
    Ended,
    Error,
    Unknown,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_freshness_truncates_to_whole_seconds() {
        let observed = Instant::now();
        assert!(is_fresh(observed, observed));
        assert!(is_fresh(observed, observed + Duration::from_millis(30_999)));
        assert!(!is_fresh(observed, observed + Duration::from_secs(31)));
    }

    #[test]
    fn a_now_before_the_observation_counts_as_age_zero() {
        let observed = Instant::now() + Duration::from_secs(60);
        assert!(is_fresh(observed, observed - Duration::from_secs(60)));
    }
}

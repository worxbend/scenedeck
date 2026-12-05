//! The operating view's source inventory: scene items, the inspected source's
//! detail, and how long an observation may steer a control.

use std::time::{Duration, Instant};

use crate::domain::audio::settings::AudioSettings;
use crate::domain::kernel::identity::{InputName, SceneName};
use crate::domain::program::studio::StudioState;

/// How long an observed control value may steer a toggle or a scene action.
pub(crate) const CONTROL_FRESHNESS: Duration = Duration::from_secs(30);

/// Whether a value observed at `observed_at` may still steer a control at
/// `now`. Ages compare in whole seconds, so up to 30.999 s still counts as
/// fresh; a `now` before the observation counts as age zero.
pub(crate) fn is_fresh(observed_at: Instant, now: Instant) -> bool {
    now.saturating_duration_since(observed_at).as_secs() <= CONTROL_FRESHNESS.as_secs()
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct ControlSnapshot {
    /// Complete membership from the same GetSceneList used for Studio state.
    pub(crate) scenes: Vec<crate::domain::program::scene::Scene>,
    pub(crate) scene: Option<SceneName>,
    pub(crate) items: Vec<SourceItem>,
    pub(crate) warnings: Vec<InventoryReadWarning>,
    pub(crate) studio: StudioState,
    pub(crate) replay_active: Option<bool>,
    pub(crate) last_replay_path: Option<String>,
    pub(crate) virtual_camera_active: Option<bool>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SourceItem {
    pub(crate) owner: SceneName,
    pub(crate) item_id: i64,
    pub(crate) input: String,
    pub(crate) input_uuid: String,
    pub(crate) kind: Option<String>,
    pub(crate) path: Vec<SceneName>,
    pub(crate) enabled: bool,
    pub(crate) ancestor_enabled: bool,
    pub(crate) is_group: bool,
    pub(crate) is_scene: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct SourceDetail {
    pub(crate) input: InputName,
    pub(crate) kind: String,
    pub(crate) filters: Vec<SourceFilter>,
    pub(crate) media: Option<MediaStatus>,
    pub(crate) audio: Option<AudioSettings>,
    pub(crate) muted: Option<bool>,
    pub(crate) volume_db: Option<f64>,
    /// Present only when the source kind has a text-editing contract; the OBS
    /// adapter decides which kinds do.
    pub(crate) text: Option<String>,
    pub(crate) text_from_file: bool,
    pub(crate) warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SourceFilter {
    pub(crate) name: String,
    pub(crate) kind: String,
    pub(crate) enabled: bool,
}
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MediaStatus {
    pub(crate) state: MediaState,
    pub(crate) duration_ms: Option<i64>,
    pub(crate) cursor_ms: Option<i64>,
}
/// A partial source inventory read. `detail` fields carry raw OBS error text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum InventoryReadWarning {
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
pub(crate) enum MediaState {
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

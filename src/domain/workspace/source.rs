//! The operating view's source inventory: scene items, the inspected source's
//! detail, and how long an observation may steer a control.

use std::time::Duration;

use crate::domain::audio::settings::AudioSettings;
use crate::domain::kernel::identity::{InputName, SceneName};
use crate::domain::program::studio::StudioState;

/// How long an observed control value may steer a toggle or a scene action.
pub const CONTROL_FRESHNESS: Duration = Duration::from_secs(30);

/// Ages compare in whole seconds, so up to 30.999 s still counts as fresh.
pub fn is_fresh(age: Duration) -> bool {
    age.as_secs() <= CONTROL_FRESHNESS.as_secs()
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

/// Only OBS's built-in text sources have a defined text-editing contract.
pub fn is_text_kind(kind: &str) -> bool {
    matches!(
        kind,
        "text_ft2_source"
            | "text_ft2_source_v2"
            | "text_gdiplus"
            | "text_gdiplus_v2"
            | "text_gdiplus_v3"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_freshness_truncates_to_whole_seconds() {
        assert!(is_fresh(Duration::ZERO));
        assert!(is_fresh(Duration::from_millis(30_999)));
        assert!(!is_fresh(Duration::from_secs(31)));
    }

    #[test]
    fn text_allowlist_excludes_browser_and_arbitrary_plugins() {
        assert!(is_text_kind("text_ft2_source"));
        assert!(is_text_kind("text_gdiplus_v2"));
        assert!(!is_text_kind("browser_source"));
        assert!(!is_text_kind("my_text_plugin"));
    }
}

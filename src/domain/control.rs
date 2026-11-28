//! Native OBS operating controls. These values contain no protocol or GTK types.

use std::time::Duration;

use i18n_embed_fl::fl;

use crate::domain::audio::gain::VolumeDb;
use crate::domain::kernel::identity::{InputName, SceneName};
use crate::infra::i18n::LANGUAGE_LOADER;

mod values;
pub use values::{
    AudioBalance, AudioSyncOffset, AudioTracks, TransitionDuration, AUDIO_TRACK_COUNT,
};

/// How long an observed control value may steer a toggle or a scene action.
pub const CONTROL_FRESHNESS: Duration = Duration::from_secs(30);

/// Ages compare in whole seconds, so up to 30.999 s still counts as fresh.
pub fn is_fresh(age: Duration) -> bool {
    age.as_secs() <= CONTROL_FRESHNESS.as_secs()
}

/// Controls whose state is independent of the currently inspected scene/source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlobalToggle {
    StudioMode,
    VirtualCamera,
}

impl ControlAction {
    pub fn global_toggle(&self) -> Option<GlobalToggle> {
        match self {
            Self::SetStudioMode(_) => Some(GlobalToggle::StudioMode),
            Self::SetVirtualCamera(_) => Some(GlobalToggle::VirtualCamera),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ControlSnapshot {
    /// Complete membership from the same GetSceneList used for Studio state.
    pub scenes: Vec<crate::domain::scene::Scene>,
    pub scene: Option<SceneName>,
    pub items: Vec<SourceItem>,
    pub warnings: Vec<WorkspaceWarning>,
    pub studio: StudioState,
    pub replay_active: Option<bool>,
    pub last_replay_path: Option<String>,
    pub virtual_camera_active: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct StudioState {
    pub enabled: Option<bool>,
    pub program: Option<SceneName>,
    pub preview: Option<SceneName>,
    pub transitions: Vec<String>,
    pub transition: Option<String>,
    pub transition_duration_ms: Option<i64>,
    pub transition_fixed: bool,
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
/// A partial workspace read. `detail` fields carry raw OBS error text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkspaceWarning {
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

impl WorkspaceWarning {
    pub fn label(&self) -> String {
        match self {
            Self::IdentityLookup { detail } => {
                fl!(
                    LANGUAGE_LOADER,
                    "workspace-warning-identity",
                    detail = detail.as_str()
                )
            }
            Self::InventoryTruncated => fl!(LANGUAGE_LOADER, "workspace-warning-truncated"),
            Self::ContainerUnavailable { path, detail } => fl!(
                LANGUAGE_LOADER,
                "workspace-warning-container",
                path = path.as_str(),
                detail = detail.as_str()
            ),
            Self::VisibilityUnavailable {
                owner,
                item,
                detail,
            } => fl!(
                LANGUAGE_LOADER,
                "workspace-warning-visibility",
                owner = owner.as_str(),
                item = item.as_str(),
                detail = detail.as_str()
            ),
            Self::RecursionStopped { path } => {
                fl!(
                    LANGUAGE_LOADER,
                    "workspace-warning-recursion",
                    path = path.as_str()
                )
            }
            Self::UsagePartial { scenes, items } => fl!(
                LANGUAGE_LOADER,
                "workspace-warning-usage-partial",
                scenes = scenes.to_string(),
                items = items.to_string()
            ),
            Self::Omitted(count) => {
                let count = *count as i64;
                fl!(LANGUAGE_LOADER, "workspace-warning-omitted", count = count)
            }
            Self::ReadFailed { detail } => detail.clone(),
        }
    }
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

impl MediaState {
    pub fn label(self) -> String {
        match self {
            Self::None => fl!(LANGUAGE_LOADER, "media-state-none"),
            Self::Playing => fl!(LANGUAGE_LOADER, "media-state-playing"),
            Self::Opening => fl!(LANGUAGE_LOADER, "media-state-opening"),
            Self::Buffering => fl!(LANGUAGE_LOADER, "media-state-buffering"),
            Self::Paused => fl!(LANGUAGE_LOADER, "media-state-paused"),
            Self::Stopped => fl!(LANGUAGE_LOADER, "media-state-stopped"),
            Self::Ended => fl!(LANGUAGE_LOADER, "media-state-ended"),
            Self::Error => fl!(LANGUAGE_LOADER, "media-state-error"),
            Self::Unknown => fl!(LANGUAGE_LOADER, "media-state-unknown"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioSettings {
    pub balance: f32,
    pub sync_offset_ms: i64,
    pub monitor: AudioMonitor,
    pub tracks: [bool; AUDIO_TRACK_COUNT],
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AudioMonitor {
    Off,
    MonitorOnly,
    MonitorAndOutput,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MediaAction {
    Play,
    Pause,
    Stop,
    Restart,
    Next,
    Previous,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ControlAction {
    SetItemEnabled {
        owner: SceneName,
        item_id: i64,
        enabled: bool,
    },
    /// A click retains the observed mode as a precondition, never a cached target.
    ActivateScene {
        scene: SceneName,
        studio_enabled: bool,
    },
    SetStudioMode(bool),
    SetProgram(SceneName),
    Take,
    SetTransition(String),
    SetTransitionDuration(TransitionDuration),
    SetRecordingPaused(bool),
    SplitRecording,
    RecordChapter(String),
    SetReplayActive(bool),
    SaveReplay,
    SetVirtualCamera(bool),
    Media {
        input: InputName,
        action: MediaAction,
    },
    SeekMedia {
        input: InputName,
        position_ms: i64,
    },
    SetFilterEnabled {
        input: InputName,
        filter: String,
        enabled: bool,
    },
    SetText {
        input: InputName,
        text: String,
    },
    SetInputMuted {
        input: InputName,
        muted: bool,
    },
    SetInputVolumeDb {
        input: InputName,
        db: VolumeDb,
    },
    SetAudioMonitor {
        input: InputName,
        monitor: AudioMonitor,
    },
    SetAudioSync {
        input: InputName,
        offset: AudioSyncOffset,
    },
    SetAudioBalance {
        input: InputName,
        balance: AudioBalance,
    },
    SetAudioTracks {
        input: InputName,
        tracks: AudioTracks,
    },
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

    #[test]
    fn workspace_warning_labels_keep_obs_detail_and_plural_counts() {
        let visibility = WorkspaceWarning::VisibilityUnavailable {
            owner: "Main".into(),
            item: "Mic".into(),
            detail: "702".into(),
        }
        .label();
        for part in ["Main", "Mic", "702"] {
            assert!(visibility.contains(part), "{visibility}");
        }
        assert!(WorkspaceWarning::Omitted(1).label().contains('1'));
        assert!(WorkspaceWarning::Omitted(8).label().contains('8'));
        assert_eq!(
            WorkspaceWarning::ReadFailed {
                detail: "raw".into()
            }
            .label(),
            "raw"
        );
    }
}

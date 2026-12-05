//! The operating view's source inventory: scene items, the inspected source's
//! detail, and how long an observation may steer a control.

use std::fmt;
use std::time::Duration;

use crate::domain::audio::input::InputPatch;
use crate::domain::audio::settings::AudioSettings;
use crate::domain::kernel::identity::{obs_name, InputName, ObsUuid, SceneName};
use crate::domain::program::studio::StudioState;

/// How long an observed control value may steer a toggle or a scene action,
/// judged with `kernel::observation::fresh_within`. Thirty whole seconds: any
/// age under 31 s still steers.
pub(crate) const CONTROL_FRESHNESS: Duration = Duration::new(30, 999_999_999);

/// The number OBS gives a scene item, `sceneItemId` in the protocol. It is
/// unique only within the scene or group that owns the item, so it addresses
/// the item only together with that owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct SceneItemId(i64);

impl SceneItemId {
    /// `None` for a negative number: OBS numbers scene items from zero up, and
    /// obs-websocket refuses a negative `sceneItemId` in every request.
    pub(crate) fn parse(raw: i64) -> Option<Self> {
        (raw >= 0).then_some(Self(raw))
    }

    /// The number to send back to OBS.
    pub(crate) fn get(self) -> i64 {
        self.0
    }
}

impl fmt::Display for SceneItemId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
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
    pub(crate) item_id: SceneItemId,
    pub(crate) input: String,
    pub(crate) input_uuid: Option<ObsUuid>,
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
    /// Optional reads that failed. The prefix is localized; `detail` is the cause.
    pub(crate) warnings: Vec<SourceReadWarning>,
}

/// One optional read that failed while inspecting a source.
///
/// `detail` is the upstream cause, including the comment OBS sent when it
/// sent one. The sentence around it is chosen with the active locale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SourceReadWarning {
    /// Built-in text defaults could not be read, so editing stays disabled.
    TextDefaults { detail: String },
    /// GetInputSettings failed.
    InputSettings { detail: String },
    /// The filter list could not be read.
    Filters { detail: String },
    /// Media status could not be read.
    Media { detail: String },
    /// Mute state could not be read, and the input was not a definite non-audio source.
    AudioMute { detail: String },
    /// Volume could not be read after mute succeeded.
    AudioVolume { detail: String },
    /// Balance, sync, monitor or tracks could not be read.
    AdvancedAudio { detail: String },
}

impl SourceDetail {
    /// Copy the parts of `patch` this detail holds.
    ///
    /// A caller that must not invent audio on a source the read did not
    /// report as audio checks that the field is already present.
    pub(crate) fn apply_patch(&mut self, patch: InputPatch) {
        if let Some(muted) = patch.mute {
            self.muted = Some(muted);
        }
        if let Some(gain) = patch.gain {
            self.volume_db = Some(f64::from(gain.db));
        }
    }
}

obs_name!(
    /// The name of a filter on an OBS source, `filterName` in the protocol.
    /// OBS keeps it unique among one source's filters, and the user can
    /// rename it.
    FilterName
);

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SourceFilter {
    pub(crate) name: FilterName,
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
    /// OBS numbered a scene item below zero, so visibility was not requested.
    InvalidItemId {
        owner: String,
        item: String,
        id: i64,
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
    use crate::domain::kernel::observation::fresh_within;
    use std::time::Instant;

    fn control_fresh(observed: Instant, now: Instant) -> bool {
        fresh_within(observed, now, CONTROL_FRESHNESS)
    }

    #[test]
    fn a_scene_item_id_is_zero_or_more() {
        assert_eq!(SceneItemId::parse(0).map(SceneItemId::get), Some(0));
        assert_eq!(SceneItemId::parse(42).map(SceneItemId::get), Some(42));
        assert_eq!(SceneItemId::parse(-1), None);
        assert_eq!(SceneItemId::parse(i64::MIN), None);
    }

    #[test]
    fn a_scene_item_id_displays_as_its_number() {
        assert_eq!(
            SceneItemId::parse(7).map(|id| id.to_string()).as_deref(),
            Some("7")
        );
    }

    #[test]
    fn a_control_observation_steers_through_its_thirtieth_second() {
        let observed = Instant::now();
        assert!(control_fresh(observed, observed));
        assert!(control_fresh(
            observed,
            observed + Duration::from_millis(30_999)
        ));
        assert!(control_fresh(observed, observed + CONTROL_FRESHNESS));
        assert!(!control_fresh(observed, observed + Duration::from_secs(31)));
    }

    #[test]
    fn a_control_observation_stamped_after_now_does_not_steer() {
        let observed = Instant::now() + Duration::from_secs(60);
        assert!(!control_fresh(
            observed,
            observed - Duration::from_millis(1)
        ));
        assert!(!control_fresh(observed, observed - Duration::from_secs(60)));
    }
}

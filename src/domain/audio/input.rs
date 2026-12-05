//! Audio inputs as OBS reports them: identity, scope, mute and gain.

use crate::domain::audio::gain::{Decibels, LinearGain};
use crate::domain::kernel::identity::{InputName, ObsIdentified, ObsUuid, SceneName};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AudioSourceScope {
    Global,
    #[default]
    ActiveScene,
    NestedScene,
    Group,
}

#[derive(Debug, Clone)]
pub(crate) struct AudioInput {
    /// The input's OBS name, which is also the name SceneDeck shows for it.
    pub(crate) id: InputName,
    /// Stable identity from the complete input inventory, when available.
    pub(crate) uuid: Option<ObsUuid>,
    pub(crate) source_scope: AudioSourceScope,
    pub(crate) parent_scene_path: Vec<SceneName>,
    pub(crate) muted: bool,
    /// The gain OBS reports as `inputVolumeMul`.
    pub(crate) volume_mul: LinearGain,
    /// The same gain as OBS reports it in `inputVolumeDb`.
    pub(crate) volume_db: Decibels,
}

impl AudioInput {
    pub(crate) fn new(
        id: InputName,
        muted: bool,
        volume_mul: LinearGain,
        volume_db: Decibels,
    ) -> Self {
        Self {
            uuid: None,
            id,
            source_scope: AudioSourceScope::ActiveScene,
            parent_scene_path: Vec::new(),
            muted,
            volume_mul,
            volume_db,
        }
    }

    pub(crate) fn with_source_context(
        mut self,
        source_scope: AudioSourceScope,
        parent_scene_path: Vec<SceneName>,
    ) -> Self {
        self.source_scope = source_scope;
        self.parent_scene_path = parent_scene_path;
        self
    }

    /// Record a gain OBS reported, which it always reports on both scales.
    pub(crate) fn set_volume(&mut self, volume_mul: LinearGain, volume_db: Decibels) {
        self.volume_mul = volume_mul;
        self.volume_db = volume_db;
    }

    /// Copy the parts of `patch` this input holds. A part the patch omits stays.
    pub(crate) fn apply_patch(&mut self, patch: InputPatch) {
        if let Some(muted) = patch.mute {
            self.muted = muted;
        }
        if let Some(gain) = patch.gain {
            self.set_volume(gain.mul, gain.db);
        }
    }

    pub(crate) fn with_identity(mut self, uuid: Option<ObsUuid>) -> Self {
        self.uuid = uuid;
        self
    }

    pub(crate) fn source_path_label(&self) -> Option<String> {
        if self.parent_scene_path.is_empty() {
            None
        } else {
            Some(self.parent_scene_path.join(" / "))
        }
    }
}

impl ObsIdentified for AudioInput {
    fn obs_name(&self) -> &str {
        &self.id
    }

    fn obs_uuid(&self) -> Option<&ObsUuid> {
        self.uuid.as_ref()
    }
}

/// Mute and gain copied onto every holder of one input.
///
/// Mute and volume arrive as separate observations, so a part this patch
/// omits stays as the holder already has it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct InputPatch {
    pub(crate) mute: Option<bool>,
    pub(crate) gain: Option<InputGain>,
}

/// The two scales OBS reports together for one input's gain.
///
/// Both `inputVolumeMul` and `inputVolumeDb` stay. Rounding can make one
/// disagree with a value derived from the other.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct InputGain {
    pub(crate) mul: LinearGain,
    pub(crate) db: Decibels,
}

impl InputPatch {
    /// A mute observation. The holder's gain stays as it is.
    pub(crate) fn mute(muted: bool) -> Self {
        Self {
            mute: Some(muted),
            gain: None,
        }
    }

    /// A gain observation on both scales. The holder's mute stays as it is.
    pub(crate) fn gain(mul: LinearGain, db: Decibels) -> Self {
        Self {
            mute: None,
            gain: Some(InputGain { mul, db }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unity() -> AudioInput {
        AudioInput::new(
            "Mic".into(),
            false,
            LinearGain::new(1.0),
            Decibels::new(0.0),
        )
    }

    #[test]
    fn a_mute_patch_leaves_gain_alone() {
        let mut input = unity();
        input.apply_patch(InputPatch::mute(true));
        assert!(input.muted);
        assert_eq!(f64::from(input.volume_mul), 1.0);
        assert_eq!(f64::from(input.volume_db), 0.0);
    }

    #[test]
    fn a_gain_patch_leaves_mute_alone() {
        let mut input = unity();
        input.apply_patch(InputPatch::gain(LinearGain::new(0.5), Decibels::new(-6.0)));
        assert!(!input.muted);
        assert_eq!(f64::from(input.volume_mul), 0.5);
        assert_eq!(f64::from(input.volume_db), -6.0);
    }
}

use i18n_embed_fl::fl;

use super::kernel::identity::{InputName, ObsIdentified, SceneName};
use crate::infra::i18n::LANGUAGE_LOADER;

/// Minimum fader gain; this position denotes exact digital silence.
pub const MIN_VOLUME_DB: f64 = -100.0;
/// Maximum gain allowed by SceneDeck's audio controls.
pub const MAX_VOLUME_DB: f64 = 0.0;

/// Convert an observed gain to decibels; invalid/nonpositive gain is silence.
pub fn volume_mul_to_db(mul: f64) -> f64 {
    if !mul.is_finite() || mul <= 0.0 {
        f64::NEG_INFINITY
    } else {
        20.0 * mul.log10()
    }
}

/// Convert a fader position to linear gain, preserving exact silence.
/// Command boundaries must validate finiteness/range before calling this.
pub fn volume_db_to_mul(db: f64) -> f64 {
    let db = sanitize_volume_db(db);
    if db <= MIN_VOLUME_DB {
        0.0
    } else {
        10.0_f64.powf(db / 20.0)
    }
}

/// A fader level SceneDeck sends to OBS: finite and inside the fader range.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VolumeDb(f64);

impl VolumeDb {
    /// The nearest fader level; an infinity lands on its bound, NaN on silence.
    pub fn clamped(db: f64) -> Self {
        if db.is_nan() {
            Self(MIN_VOLUME_DB)
        } else {
            Self(db.clamp(MIN_VOLUME_DB, MAX_VOLUME_DB))
        }
    }
}

impl TryFrom<f64> for VolumeDb {
    type Error = &'static str;

    fn try_from(db: f64) -> Result<Self, Self::Error> {
        if (MIN_VOLUME_DB..=MAX_VOLUME_DB).contains(&db) {
            Ok(Self(db))
        } else {
            Err("audio level must be -100–0 dB")
        }
    }
}

impl From<VolumeDb> for f64 {
    fn from(db: VolumeDb) -> Self {
        db.0
    }
}

/// Clamp an observed gain to the finite fader range.
pub fn sanitize_volume_db(db: f64) -> f64 {
    if db.is_finite() {
        db.clamp(MIN_VOLUME_DB, MAX_VOLUME_DB)
    } else {
        MIN_VOLUME_DB
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum AudioSourceScope {
    Global,
    #[default]
    ActiveScene,
    NestedScene,
    Group,
}

impl AudioSourceScope {
    pub fn label(self) -> String {
        match self {
            Self::Global => fl!(LANGUAGE_LOADER, "audio-scope-global"),
            Self::ActiveScene => fl!(LANGUAGE_LOADER, "audio-scope-active"),
            Self::NestedScene => fl!(LANGUAGE_LOADER, "audio-scope-nested"),
            Self::Group => fl!(LANGUAGE_LOADER, "audio-scope-group"),
        }
    }

    pub const fn css_class(self) -> &'static str {
        match self {
            Self::Global => "audio-scope-global",
            Self::ActiveScene => "audio-scope-active",
            Self::NestedScene => "audio-scope-nested",
            Self::Group => "audio-scope-group",
        }
    }
}

#[derive(Debug, Clone)]
pub struct AudioInput {
    pub id: InputName,
    /// Stable identity from the complete input inventory, when available.
    pub uuid: Option<String>,
    pub name: String,
    pub display_name: String,
    pub source_scope: AudioSourceScope,
    pub parent_scene_path: Vec<SceneName>,
    pub muted: bool,
    /// Linear gain multiplier (1.0 = 0 dB, 0.0 = silence).
    pub volume_mul: f64,
    /// Gain in decibels.
    pub volume_db: f64,
}

impl AudioInput {
    pub fn new(id: InputName, muted: bool, volume_mul: f64, volume_db: f64) -> Self {
        Self {
            uuid: None,
            display_name: id.to_string(),
            name: id.to_string(),
            id,
            source_scope: AudioSourceScope::ActiveScene,
            parent_scene_path: Vec::new(),
            muted,
            volume_mul,
            volume_db,
        }
    }

    pub fn with_source_context(
        mut self,
        source_scope: AudioSourceScope,
        parent_scene_path: Vec<SceneName>,
    ) -> Self {
        self.source_scope = source_scope;
        self.parent_scene_path = parent_scene_path;
        self
    }

    pub fn with_identity(mut self, uuid: Option<String>) -> Self {
        self.uuid = uuid;
        self
    }

    pub fn source_path_label(&self) -> Option<String> {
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

    fn obs_uuid(&self) -> Option<&str> {
        self.uuid.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_db_accepts_only_the_finite_fader_range() {
        for db in [MIN_VOLUME_DB, -6.0, MAX_VOLUME_DB] {
            assert_eq!(VolumeDb::try_from(db).map(f64::from), Ok(db));
        }
        for db in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -100.1, 0.1] {
            assert!(VolumeDb::try_from(db).is_err(), "{db}");
        }
    }

    #[test]
    fn clamped_volume_db_stays_finite_and_in_range() {
        assert_eq!(f64::from(VolumeDb::clamped(-6.0)), -6.0);
        assert_eq!(f64::from(VolumeDb::clamped(-250.0)), MIN_VOLUME_DB);
        assert_eq!(
            f64::from(VolumeDb::clamped(f64::NEG_INFINITY)),
            MIN_VOLUME_DB
        );
        assert_eq!(f64::from(VolumeDb::clamped(f64::INFINITY)), MAX_VOLUME_DB);
        assert_eq!(f64::from(VolumeDb::clamped(f64::NAN)), MIN_VOLUME_DB);
    }
}

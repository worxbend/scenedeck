//! Saved audio values retain exact observed gain and stable input identity.

use crate::domain::audio::gain::PRESET_RANGE;
use crate::domain::kernel::identity::{targets_distinct, InputRef};
use crate::domain::kernel::label::LabelPolicy;
use serde::{Deserialize, Serialize};

mod library;
mod run;

pub(crate) use library::{PresetLibrary, PresetLibraryError};
#[cfg(test)]
pub(crate) use run::PRESET_REVIEW_WINDOW;
pub(crate) use run::{
    matching_input, PlannedInput, PresetOutcome, PresetPhase, PresetPlan, PresetProperty,
    PresetRun, ReviewedPlan, StepNote,
};

pub(crate) const PRESET_LIMIT: usize = 64;
pub(crate) const INPUT_LIMIT: usize = 64;

/// Finite OBS linear gain, including digital silence and positive dB levels.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "f64", into = "f64")]
pub(crate) struct PresetGain(f64);

// Construction and deserialization reject NaN, making equality reflexive.
impl Eq for PresetGain {}

impl TryFrom<f64> for PresetGain {
    type Error = &'static str;
    fn try_from(value: f64) -> Result<Self, Self::Error> {
        if value.is_finite() && PRESET_RANGE.contains(&value) {
            Ok(Self(value))
        } else {
            Err("Audio preset gain must be finite and between 0 and 20")
        }
    }
}
impl From<PresetGain> for f64 {
    fn from(value: PresetGain) -> Self {
        value.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PresetInput {
    pub(crate) target: InputRef,
    pub(crate) muted: bool,
    pub(crate) gain: PresetGain,
}

/// One to [`INPUT_LIMIT`] named inputs, no two sharing a name or an identity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "PresetRecord")]
pub(crate) struct AudioPreset {
    inputs: Vec<PresetInput>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PresetRecord {
    inputs: Vec<PresetInput>,
}

/// A preset name round-trips exactly, so one visible name is one preset.
pub(crate) const NAME_POLICY: LabelPolicy = LabelPolicy::Exact { max_chars: 80 };

impl AudioPreset {
    pub(crate) fn try_new(inputs: Vec<PresetInput>) -> Result<Self, &'static str> {
        let targets: Vec<&InputRef> = inputs.iter().map(|input| &input.target).collect();
        valid_targets(&targets)?;
        Ok(Self { inputs })
    }

    pub(crate) fn inputs(&self) -> &[PresetInput] {
        &self.inputs
    }
}

impl TryFrom<PresetRecord> for AudioPreset {
    type Error = &'static str;
    fn try_from(record: PresetRecord) -> Result<Self, Self::Error> {
        Self::try_new(record.inputs)
    }
}

/// The input targets one preset, or one reviewed plan of it, may hold.
fn valid_targets(targets: &[&InputRef]) -> Result<(), &'static str> {
    if targets.is_empty() {
        return Err("audio preset needs an input");
    }
    if targets.len() > INPUT_LIMIT {
        return Err("audio preset has too many inputs");
    }
    if targets.iter().any(|target| target.name.is_empty()) {
        return Err("audio preset input name is blank");
    }
    if !targets_distinct(targets) {
        return Err("audio preset inputs collide");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::kernel::identity::ObsUuid;
    use crate::storage::registry::SceneRegistry;

    #[test]
    fn old_registries_default_empty_and_presets_preserve_exact_gain_and_identity() {
        let mut registry: SceneRegistry = serde_json::from_str("{}").unwrap();
        assert!(registry.audio_presets.is_empty());
        for (name, gain) in [
            ("Silence", 0.0),
            ("Quiet", 0.0000001),
            ("Music", 0.25118863582611084),
            ("Boost", 20.0),
        ] {
            let input = PresetInput {
                target: InputRef {
                    name: "Microphone".into(),
                    uuid: ObsUuid::parse("input-1"),
                },
                muted: false,
                gain: PresetGain::try_from(gain).unwrap(),
            };
            let preset = AudioPreset::try_new(vec![input]).unwrap();
            registry.audio_presets.save(name, preset, None).unwrap();
        }
        let loaded: SceneRegistry =
            serde_json::from_str(&serde_json::to_string(&registry).unwrap()).unwrap();
        assert_eq!(loaded, registry);
    }

    #[test]
    fn malformed_presets_never_silently_clamp_or_drop_targets() {
        for gain in [f64::NAN, f64::INFINITY, -1.0, 20.1] {
            assert!(PresetGain::try_from(gain).is_err());
        }
        let valid = serde_json::json!({"audio_presets":{"Show":{"inputs":[{"target":{"name":"Mic","uuid":"one"},"muted":true,"gain":0.5}]}}});
        for gain in [-1.0, 20.1] {
            let mut value = valid.clone();
            value["audio_presets"]["Show"]["inputs"][0]["gain"] = gain.into();
            assert!(serde_json::from_value::<SceneRegistry>(value).is_err());
        }
        let mut duplicate = valid.clone();
        let mut renamed = duplicate["audio_presets"]["Show"]["inputs"][0].clone();
        renamed["target"]["name"] = "Renamed".into();
        duplicate["audio_presets"]["Show"]["inputs"]
            .as_array_mut()
            .unwrap()
            .push(renamed);
        assert!(serde_json::from_value::<SceneRegistry>(duplicate).is_err());
        let mut empty = valid;
        empty["audio_presets"]["Show"]["inputs"] = serde_json::json!([]);
        assert!(serde_json::from_value::<SceneRegistry>(empty).is_err());
        assert_eq!(
            AudioPreset::try_new(Vec::new()).unwrap_err(),
            "audio preset needs an input"
        );
        assert_eq!(NAME_POLICY.admit(" "), None);
        assert_eq!(NAME_POLICY.admit("Show\nOther"), None);
    }

    #[test]
    fn try_new_names_each_failed_input_check() {
        let input = |name: &str| PresetInput {
            target: InputRef {
                name: name.into(),
                uuid: ObsUuid::parse("id"),
            },
            muted: false,
            gain: PresetGain::try_from(1.0).unwrap(),
        };
        assert_eq!(
            AudioPreset::try_new(vec![input("")]).unwrap_err(),
            "audio preset input name is blank"
        );
        let crowded: Vec<_> = (0..=INPUT_LIMIT)
            .map(|index| input(&format!("in-{index}")))
            .collect();
        assert_eq!(
            AudioPreset::try_new(crowded).unwrap_err(),
            "audio preset has too many inputs"
        );
        assert_eq!(
            AudioPreset::try_new(vec![input("Mic"), input("Mic")]).unwrap_err(),
            "audio preset inputs collide"
        );
    }
}

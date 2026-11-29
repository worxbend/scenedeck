//! Saved audio values retain exact observed gain and stable input identity.

use crate::domain::audio::gain::PRESET_RANGE;
use crate::domain::kernel::identity::targets_distinct;
use crate::domain::kernel::label::LabelPolicy;
use crate::domain::workspace::operator_action::ActionTarget;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod run;
pub(crate) use run::*;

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
    pub target: ActionTarget,
    pub muted: bool,
    pub gain: PresetGain,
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

const INVALID_PRESETS: &str = "Invalid or excessive audio presets";

/// A preset name round-trips exactly, so one visible name is one preset.
pub(crate) const NAME_POLICY: LabelPolicy = LabelPolicy::Exact { max_chars: 80 };

impl AudioPreset {
    pub(crate) fn try_new(inputs: Vec<PresetInput>) -> Result<Self, &'static str> {
        let targets: Vec<&ActionTarget> = inputs.iter().map(|input| &input.target).collect();
        if valid_targets(&targets) {
            Ok(Self { inputs })
        } else {
            Err(INVALID_PRESETS)
        }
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
fn valid_targets(targets: &[&ActionTarget]) -> bool {
    !targets.is_empty()
        && targets.len() <= INPUT_LIMIT
        && targets.iter().all(|target| !target.name.is_empty())
        && targets_distinct(targets)
}

pub(crate) fn deserialize_presets<'de, D>(
    deserializer: D,
) -> Result<BTreeMap<String, AudioPreset>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let presets = BTreeMap::<String, AudioPreset>::deserialize(deserializer)?;
    if presets.len() > PRESET_LIMIT || presets.keys().any(|name| NAME_POLICY.admit(name).is_none())
    {
        return Err(serde::de::Error::custom(INVALID_PRESETS));
    }
    Ok(presets)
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
                target: ActionTarget {
                    name: "Microphone".into(),
                    uuid: ObsUuid::new("input-1"),
                },
                muted: false,
                gain: PresetGain::try_from(gain).unwrap(),
            };
            let preset = AudioPreset::try_new(vec![input]).unwrap();
            registry.audio_presets.insert(name.into(), preset);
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
        assert!(AudioPreset::try_new(Vec::new()).is_err());
        assert_eq!(NAME_POLICY.admit(" "), None);
        assert_eq!(NAME_POLICY.admit("Show\nOther"), None);
    }
}

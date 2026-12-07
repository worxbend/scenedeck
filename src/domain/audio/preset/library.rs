//! The saved presets of one show: exact names, and no more than the cap.

use super::{AudioPreset, NAME_POLICY, PRESET_LIMIT};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;

/// Why a preset was not saved, renamed or deleted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PresetLibraryError {
    /// Blank, too long, or not the exact typed text.
    Name,
    /// Another preset already keeps this name.
    Duplicate,
    /// The library already holds [`PRESET_LIMIT`] presets.
    Full,
    /// The named preset is not in the library.
    Missing,
}

/// Named presets for one connection and scene collection.
///
/// The name policy is exact, at most 80 characters. A file and a mutation
/// share that rule and the preset cap, so a library cannot hold a preset the
/// loader would reject.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct PresetLibrary {
    presets: BTreeMap<String, AudioPreset>,
}

impl PresetLibrary {
    pub(crate) fn is_empty(&self) -> bool {
        self.presets.is_empty()
    }

    #[cfg(test)]
    pub(crate) fn contains_key(&self, name: &str) -> bool {
        self.presets.contains_key(name)
    }

    pub(crate) fn get(&self, name: &str) -> Option<&AudioPreset> {
        self.presets.get(name)
    }

    pub(crate) fn keys(&self) -> impl Iterator<Item = &String> {
        self.presets.keys()
    }

    pub(crate) fn values(&self) -> impl Iterator<Item = &AudioPreset> {
        self.presets.values()
    }

    /// Stores `preset` under `name`.
    ///
    /// `selected` is the preset open in the editor. That preset may be
    /// replaced under its own name, even when the library is full. Any other
    /// name already stored is refused. The name is not trimmed: the editor
    /// trims what the operator typed, and the policy then keeps it exactly.
    pub(crate) fn save(
        &mut self,
        name: &str,
        preset: AudioPreset,
        selected: Option<&str>,
    ) -> Result<(), PresetLibraryError> {
        let Some(name) = admitted(name) else {
            return Err(PresetLibraryError::Name);
        };
        if self.presets.contains_key(name) {
            if selected != Some(name) {
                return Err(PresetLibraryError::Duplicate);
            }
        } else if self.presets.len() >= PRESET_LIMIT {
            return Err(PresetLibraryError::Full);
        }
        self.presets.insert(name.to_string(), preset);
        Ok(())
    }

    /// Moves `from` to `to`. The new name must be free, including when it is
    /// the same text: renaming a preset onto itself is a duplicate.
    pub(crate) fn rename(&mut self, from: &str, to: &str) -> Result<(), PresetLibraryError> {
        let Some(to) = admitted(to) else {
            return Err(PresetLibraryError::Name);
        };
        if self.presets.contains_key(to) {
            return Err(PresetLibraryError::Duplicate);
        }
        let Some(preset) = self.presets.remove(from) else {
            return Err(PresetLibraryError::Missing);
        };
        self.presets.insert(to.to_string(), preset);
        Ok(())
    }

    /// Drops `name`. `Missing` when the library has no such preset.
    pub(crate) fn delete(&mut self, name: &str) -> Result<AudioPreset, PresetLibraryError> {
        self.presets.remove(name).ok_or(PresetLibraryError::Missing)
    }

    #[cfg(test)]
    pub(crate) fn clear(&mut self) {
        self.presets.clear();
    }

    fn parse(presets: BTreeMap<String, AudioPreset>) -> Result<Self, PresetLibraryError> {
        if presets.keys().any(|name| admitted(name).is_none()) {
            return Err(PresetLibraryError::Name);
        }
        if presets.len() > PRESET_LIMIT {
            return Err(PresetLibraryError::Full);
        }
        Ok(Self { presets })
    }
}

/// The name the policy stores, or `None` when it refuses `name`.
fn admitted(name: &str) -> Option<&str> {
    NAME_POLICY.admit(name)
}

impl Serialize for PresetLibrary {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.presets.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for PresetLibrary {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let presets = BTreeMap::<String, AudioPreset>::deserialize(deserializer)?;
        Self::parse(presets).map_err(|error| serde::de::Error::custom(format!("{error:?}")))
    }
}

#[cfg(test)]
impl std::ops::Index<&str> for PresetLibrary {
    type Output = AudioPreset;

    fn index(&self, name: &str) -> &AudioPreset {
        &self.presets[name]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::audio::preset::{PresetGain, PresetInput};
    use crate::domain::kernel::identity::{InputRef, ObsUuid};

    fn preset(name: &str) -> AudioPreset {
        AudioPreset::try_new(vec![PresetInput {
            target: InputRef {
                name: name.into(),
                uuid: ObsUuid::parse("id"),
            },
            muted: false,
            gain: PresetGain::try_from(1.0).unwrap(),
        }])
        .unwrap()
    }

    fn sample() -> serde_json::Value {
        serde_json::json!({
            "Show": {
                "inputs": [{
                    "target": {"name": "Mic", "uuid": "one"},
                    "muted": false,
                    "gain": 1.0
                }]
            }
        })
    }

    #[test]
    fn save_rename_and_delete_keep_the_exact_name_and_the_cap() {
        let mut library = PresetLibrary::default();
        assert_eq!(
            library.save(" Show", preset("Mic"), None),
            Err(PresetLibraryError::Name)
        );
        assert_eq!(
            library.save("Show ", preset("Mic"), None),
            Err(PresetLibraryError::Name)
        );
        assert_eq!(
            library.save(&"n".repeat(81), preset("Mic"), None),
            Err(PresetLibraryError::Name)
        );
        library.save("Show", preset("Mic"), None).unwrap();
        assert_eq!(
            library.save("Show", preset("Mic"), None),
            Err(PresetLibraryError::Duplicate)
        );
        library.save("Show", preset("Other"), Some("Show")).unwrap();
        assert_eq!(library["Show"].inputs()[0].target.name, "Other");

        for index in 1..PRESET_LIMIT {
            library
                .save(&format!("Take {index}"), preset("Mic"), None)
                .unwrap();
        }
        assert_eq!(library.presets.len(), PRESET_LIMIT);
        assert_eq!(
            library.save("One more", preset("Mic"), None),
            Err(PresetLibraryError::Full)
        );
        library.save("Show", preset("Mic"), Some("Show")).unwrap();

        assert_eq!(
            library.rename("Show", "Take 1"),
            Err(PresetLibraryError::Duplicate)
        );
        assert_eq!(
            library.rename("Show", "Show"),
            Err(PresetLibraryError::Duplicate)
        );
        assert_eq!(
            library.rename("Missing", "Fresh"),
            Err(PresetLibraryError::Missing)
        );
        library.rename("Show", "Fresh").unwrap();
        assert!(!library.contains_key("Show"));
        assert!(library.contains_key("Fresh"));
        library.delete("Fresh").unwrap();
        assert_eq!(library.delete("Fresh"), Err(PresetLibraryError::Missing));
    }

    #[test]
    fn a_file_refuses_a_blank_name_or_a_library_past_the_cap() {
        let mut blank = sample();
        blank[" "] = blank["Show"].clone();
        blank.as_object_mut().unwrap().remove("Show");
        let blank_name = serde_json::from_value::<PresetLibrary>(blank).unwrap_err();
        assert!(blank_name.to_string().contains("Name"), "{blank_name}");

        let mut crowded = serde_json::Map::new();
        for index in 0..=PRESET_LIMIT {
            crowded.insert(format!("Take {index}"), sample()["Show"].clone());
        }
        let past_cap = serde_json::from_value::<PresetLibrary>(serde_json::Value::Object(crowded))
            .unwrap_err();
        assert!(past_cap.to_string().contains("Full"), "{past_cap}");
        let loaded: PresetLibrary = serde_json::from_value(sample()).unwrap();
        assert_eq!(loaded["Show"].inputs()[0].target.name, "Mic");
    }
}

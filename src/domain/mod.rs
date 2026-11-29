//! Pure application concepts, free of GTK and of the OBS protocol.

pub(crate) mod appearance;
pub(crate) mod audio;
pub(crate) mod capabilities;
pub(crate) mod connection;
pub(crate) mod control;
pub(crate) mod curation;
pub(crate) mod diagnostics;
pub(crate) mod kernel;
pub(crate) mod obs;
pub(crate) mod outputs;
pub(crate) mod program;
pub(crate) mod reporting;
pub(crate) mod revision;
#[cfg(test)]
pub(crate) mod test_support;
pub(crate) mod workspace;

#[cfg(test)]
mod tests {
    use super::appearance::{
        language::Language, motion::MotionLevel, preference::UiDensity, theme::ThemeMode,
    };
    use super::audio::mixer::{MixerGrouping, MixerMode};
    use super::program::hotkey::{LeaderKey, SceneHotkeyStyle};

    /// Round-trip a value through JSON and assert it comes back unchanged, and
    /// that what was written is the type's own `as_str` spelling.
    macro_rules! assert_round_trips {
        ($value:expr) => {{
            let value = $value;
            let json = serde_json::to_string(&value).expect("serialize");
            assert_eq!(json, format!("\"{}\"", value.as_str()));
            assert_eq!(serde_json::from_str(&json).ok(), Some(value));
        }};
    }

    #[test]
    fn every_string_enum_round_trips_through_its_own_spelling() {
        for mode in [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark] {
            assert_round_trips!(mode);
        }
        for language in Language::ALL {
            assert_round_trips!(language);
        }
        for density in [UiDensity::Compact, UiDensity::Comfortable] {
            assert_round_trips!(density);
        }
        for motion in MotionLevel::ALL {
            assert_round_trips!(motion);
        }
        for style in SceneHotkeyStyle::ALL {
            assert_round_trips!(style);
        }
        for leader in LeaderKey::ALL {
            assert_round_trips!(leader);
        }
        for mode in [
            MixerMode::ActiveScene,
            MixerMode::SelectedScene,
            MixerMode::PinnedScene,
        ] {
            assert_round_trips!(mode);
        }
        for grouping in [
            MixerGrouping::Scope,
            MixerGrouping::ScenePath,
            MixerGrouping::None,
        ] {
            assert_round_trips!(grouping);
        }
    }

    #[test]
    fn an_unknown_spelling_falls_back_instead_of_failing_the_load() {
        // Reading is total on purpose: a value this build does not recognize —
        // a setting from a newer version, or a hand-edited config — must not
        // fail the whole config load and take every other setting with it.
        assert_eq!(
            serde_json::from_str::<ThemeMode>("\"chartreuse\"").unwrap(),
            ThemeMode::System
        );
        assert_eq!(
            serde_json::from_str::<MixerMode>("\"whatever\"").unwrap(),
            MixerMode::ActiveScene
        );
    }
}

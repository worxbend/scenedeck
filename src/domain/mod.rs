//! Pure application concepts, free of GTK and of the OBS protocol.

pub mod appearance;
pub(crate) mod audio;
pub(crate) mod capabilities;
pub(crate) mod connection;
pub mod control;
pub(crate) mod curation;
pub(crate) mod diagnostics;
pub(crate) mod kernel;
pub mod obs;
pub(crate) mod outputs;
pub(crate) mod program;
pub(crate) mod reporting;
pub(crate) mod revision;
#[cfg(test)]
pub(crate) mod test_support;
pub(crate) mod workspace;

// Paths from before the bounded-context directories. P4-T13 moves the
// remaining callers to the context paths and deletes these.
pub(crate) use audio::preset as audio_preset;
pub(crate) use audio::{meter, mixer};
pub(crate) use curation::icon;
pub(crate) use diagnostics::{diagnostic, health, preflight};
pub(crate) use kernel::string_enum::string_enum_serde;
pub(crate) use outputs::{output, output_result};
pub(crate) use program::{graph, hotkey, role, scene};
pub(crate) use reporting::{bookmark, session_report, stats};
pub(crate) use workspace::{action_shortcut, operator_action, operator_input};

pub(crate) mod registry {
    pub(crate) use super::curation::snapshot::{SceneMetadata, SceneRegistrySnapshot};
    pub(crate) use super::program::policy::GraphDependencyPolicy;
    #[cfg(test)]
    pub(crate) use super::program::policy::RoleDependency;
}

pub(crate) mod workflow {
    pub(crate) use super::kernel::scope::ScopeBinding;
    pub(crate) use super::reporting::activity::{ActivityLog, ActivityOrigin, ActivityRecord};
}

#[cfg(test)]
mod tests {
    use super::appearance::{
        language::Language, motion::MotionLevel, preference::UiDensity, theme::ThemeMode,
    };
    use super::hotkey::{LeaderKey, SceneHotkeyStyle};
    use super::mixer::{MixerGrouping, MixerMode};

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

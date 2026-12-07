//! Labels for the Audio context: source scopes, mixer modes, mixer
//! groupings, meter channels, and audio preset phases and outcomes.

use crate::fl;

use super::LocalizedLabel;
use crate::domain::audio::input::AudioSourceScope;
use crate::domain::audio::mixer::{MixerGrouping, MixerMode};
use crate::domain::audio::preset::{PresetOutcome, PresetPhase};
use crate::domain::kernel::identity::SceneName;
use crate::infra::i18n::LANGUAGE_LOADER;

/// Joined parent-scene names for a mixer group title, search text, or tooltip.
///
/// An empty path is a global source and has no scene path to show.
pub(crate) fn source_path_label(parent_scene_path: &[SceneName]) -> Option<String> {
    if parent_scene_path.is_empty() {
        None
    } else {
        Some(parent_scene_path.join(" / "))
    }
}

impl LocalizedLabel for AudioSourceScope {
    fn label(&self) -> String {
        match self {
            Self::Global => fl!(LANGUAGE_LOADER, "audio-scope-global"),
            Self::ActiveScene => fl!(LANGUAGE_LOADER, "audio-scope-active"),
            Self::NestedScene => fl!(LANGUAGE_LOADER, "audio-scope-nested"),
            Self::Group => fl!(LANGUAGE_LOADER, "audio-scope-group"),
        }
    }
}

impl LocalizedLabel for MixerMode {
    fn label(&self) -> String {
        match self {
            Self::ActiveScene => fl!(LANGUAGE_LOADER, "mixer-mode-active"),
            Self::SelectedScene => fl!(LANGUAGE_LOADER, "mixer-mode-selected"),
            Self::PinnedScene => fl!(LANGUAGE_LOADER, "mixer-mode-pinned"),
        }
    }
}

/// What the Mixer page shows in a mode, for its controls group.
pub(crate) fn mixer_mode_description(mode: MixerMode) -> String {
    match mode {
        MixerMode::ActiveScene => fl!(LANGUAGE_LOADER, "mixer-mode-active-desc"),
        MixerMode::SelectedScene => fl!(LANGUAGE_LOADER, "mixer-mode-selected-desc"),
        MixerMode::PinnedScene => fl!(LANGUAGE_LOADER, "mixer-mode-pinned-desc"),
    }
}

impl LocalizedLabel for MixerGrouping {
    fn label(&self) -> String {
        match self {
            Self::Scope => fl!(LANGUAGE_LOADER, "mixer-grouping-scope"),
            Self::ScenePath => fl!(LANGUAGE_LOADER, "mixer-grouping-scene-path"),
            Self::None => fl!(LANGUAGE_LOADER, "mixer-grouping-none"),
        }
    }
}

/// User-facing name for a channel position, given the input's channel count.
///
/// Mono and stereo get plain names; anything wider uses the surround order OBS
/// documents, and unexpected extra channels fall back to their index.
pub(crate) fn channel_label(channel: usize, channel_count: usize) -> String {
    if channel_count <= 1 {
        return fl!(LANGUAGE_LOADER, "audio-meter-channel-mono");
    }
    if channel_count == 2 {
        return match channel {
            0 => fl!(LANGUAGE_LOADER, "audio-meter-channel-left"),
            _ => fl!(LANGUAGE_LOADER, "audio-meter-channel-right"),
        };
    }
    match channel {
        0 => fl!(LANGUAGE_LOADER, "audio-meter-channel-front-left"),
        1 => fl!(LANGUAGE_LOADER, "audio-meter-channel-front-right"),
        2 => fl!(LANGUAGE_LOADER, "audio-meter-channel-front-center"),
        3 => fl!(LANGUAGE_LOADER, "audio-meter-channel-lfe"),
        4 => fl!(LANGUAGE_LOADER, "audio-meter-channel-rear-left"),
        5 => fl!(LANGUAGE_LOADER, "audio-meter-channel-rear-right"),
        6 => fl!(LANGUAGE_LOADER, "audio-meter-channel-side-left"),
        7 => fl!(LANGUAGE_LOADER, "audio-meter-channel-side-right"),
        other => fl!(
            LANGUAGE_LOADER,
            "audio-meter-channel-numbered",
            index = (other + 1).to_string()
        ),
    }
}

impl LocalizedLabel for PresetPhase {
    fn label(&self) -> String {
        match self {
            Self::Pending => fl!(LANGUAGE_LOADER, "preset-pending"),
            Self::Running => fl!(LANGUAGE_LOADER, "preset-running"),
            Self::Observed => fl!(LANGUAGE_LOADER, "preset-observed"),
            Self::Unchanged => fl!(LANGUAGE_LOADER, "preset-unchanged"),
            Self::Missing => fl!(LANGUAGE_LOADER, "preset-missing"),
            Self::Changed => fl!(LANGUAGE_LOADER, "preset-changed"),
            Self::Failed => fl!(LANGUAGE_LOADER, "preset-failed"),
            Self::Unconfirmed => fl!(LANGUAGE_LOADER, "preset-unconfirmed"),
            Self::Cancelled => fl!(LANGUAGE_LOADER, "preset-cancelled"),
        }
    }
}

/// One input's preset result: its phase, the gain and mute acknowledgements,
/// and any detail OBS reported. The controller logs it and the preset dialog
/// shows it.
pub(crate) fn preset_outcome_description(outcome: &PresetOutcome) -> String {
    let acknowledgements = fl!(
        LANGUAGE_LOADER,
        "preset-acknowledgements",
        gain = if outcome.gain_ack { "✓" } else { "—" },
        mute = if outcome.mute_ack { "✓" } else { "—" }
    );
    let phase = outcome.phase.label();
    match outcome.detail.as_deref() {
        Some(detail) => fl!(
            LANGUAGE_LOADER,
            "preset-outcome-with-detail",
            phase = phase,
            acknowledgements = acknowledgements,
            detail = detail
        ),
        None => fl!(
            LANGUAGE_LOADER,
            "preset-outcome",
            phase = phase,
            acknowledgements = acknowledgements
        ),
    }
}

/// The activity-log line for one input of a preset run.
pub(crate) fn preset_activity_line(preset: &str, input: &str, outcome: &PresetOutcome) -> String {
    fl!(
        LANGUAGE_LOADER,
        "preset-activity",
        preset = preset,
        input = input,
        outcome = preset_outcome_description(outcome)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_path_label_joins_parent_scenes_and_omits_an_empty_path() {
        assert_eq!(source_path_label(&[]), None);
        assert_eq!(
            source_path_label(&["Studio".into(), "Guest".into()]).as_deref(),
            Some("Studio / Guest")
        );
    }

    #[test]
    fn channel_labels_follow_the_reported_channel_count() {
        assert_eq!(channel_label(0, 1), "Mono");
        assert_eq!(channel_label(0, 2), "Left");
        assert_eq!(channel_label(1, 2), "Right");
        assert_eq!(channel_label(3, 6), "LFE");
        assert_eq!(channel_label(7, 8), "Side right");
        assert_eq!(channel_label(9, 10), "Channel 10");
    }

    #[test]
    fn outcome_descriptions_mark_acknowledgements_and_append_detail() {
        let observed = PresetOutcome {
            phase: PresetPhase::Observed,
            gain_ack: true,
            mute_ack: false,
            ..PresetOutcome::default()
        };
        assert_eq!(
            preset_outcome_description(&observed),
            "Values confirmed by OBS · OBS acknowledgements: gain ✓, mute —"
        );

        let failed = PresetOutcome {
            phase: PresetPhase::Failed,
            mute_ack: true,
            detail: Some("input gone".into()),
            ..PresetOutcome::default()
        };
        assert_eq!(
            preset_outcome_description(&failed),
            "Request failed · OBS acknowledgements: gain —, mute ✓ · input gone"
        );
        assert_eq!(
            preset_activity_line("Show", "Mic", &observed),
            "Show · Mic: Values confirmed by OBS · OBS acknowledgements: gain ✓, mute —"
        );
    }
}

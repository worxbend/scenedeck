//! Every closed enum this layer names has a usable English label.
//!
//! A label is usable when it resolves to catalog text, is not empty, does
//! not read like a Fluent message id, and differs from every other label for
//! the same enum. Distinctness is checked in `en` only: a translation may
//! legitimately use one word for two values.
//!
//! [`every_variant!`] and [`every_sample!`] build each enum's values from
//! one list that also feeds an exhaustive `match`, so a new variant fails to
//! compile here until it joins the list, and from then on its label is
//! checked like the rest.

use std::collections::HashSet;
use std::fmt::Debug;

use super::appearance::language_display_name;
use super::audio::mixer_mode_description;
use super::curation::no_icon_label;
use super::diagnostics::{diagnostic_count_label, health_alert_title};
use super::program::{edge_status_tooltip, role_description, unassigned_role_label};
use super::LocalizedLabel;
use crate::domain::appearance::language::Language;
use crate::domain::audio::input::AudioSourceScope;
use crate::domain::audio::mixer::{MixerGrouping, MixerMode};
use crate::domain::audio::preset::PresetPhase;
use crate::domain::connection::status::ObsStatus;
use crate::domain::control::resolution::ObservedActionState;
use crate::domain::curation::icon::{IconChoice, ICON_CATALOGUE};
use crate::domain::diagnostics::diagnostic::DiagnosticSeverity;
use crate::domain::diagnostics::health::AlertPhase;
use crate::domain::outputs::output::{OutputKind, OutputRunState};
use crate::domain::outputs::output_result::{OutputResultKind, OutputResultStatus};
use crate::domain::program::graph::EdgeStatus;
use crate::domain::program::hotkey::{LeaderKey, SceneHotkeyStyle};
use crate::domain::program::role::SceneRole;
use crate::domain::reporting::activity::ActivityOrigin;
use crate::domain::reporting::session_report::{HealthAlertKind, HealthPhase, ReportEndReason};
use crate::domain::workspace::source::{InventoryReadWarning, MediaState};

/// Every variant of a fieldless enum, in the listed order.
///
/// The `match` has no wildcard, so the list cannot fall behind the enum.
macro_rules! every_variant {
    ($enum:ident { $($variant:ident),+ $(,)? }) => {{
        let _listed_exhaustively: fn($enum) = |value| match value {
            $($enum::$variant)|+ => {}
        };
        [$($enum::$variant),+]
    }};
}

/// Sample values for every variant of an enum whose variants carry data.
///
/// Each variant names the samples that stand for it. The `match` has no
/// wildcard, so the list cannot fall behind the enum, and each sample must
/// be the variant it is listed under.
macro_rules! every_sample {
    ($enum:ident { $($variant:ident => $samples:expr),+ $(,)? }) => {{
        let _listed_exhaustively: fn(&$enum) = |value| match value {
            $($enum::$variant { .. })|+ => {}
        };
        let mut every = Vec::new();
        $(
            for sample in $samples {
                assert!(
                    matches!(sample, $enum::$variant { .. }),
                    "{sample:?} is listed under {}::{}",
                    stringify!($enum),
                    stringify!($variant),
                );
                every.push(sample);
            }
        )+
        every
    }};
}

/// What the loader renders for an id that no catalog defines.
const UNRESOLVED_MARKER: &str = "No localization for id:";

/// Lowercase words joined by hyphens, the shape of a Fluent message id.
fn looks_like_message_id(text: &str) -> bool {
    text.contains('-')
        && text
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Fails unless each label is resolved, non-empty, not id-shaped, and unique
/// within `labels`.
fn assert_usable_and_distinct<T: Debug>(what: &str, labels: impl IntoIterator<Item = (T, String)>) {
    let mut seen = HashSet::new();
    for (value, label) in labels {
        assert!(
            !label.trim().is_empty(),
            "{what}: {value:?} has an empty label"
        );
        assert!(
            !label.contains(UNRESOLVED_MARKER),
            "{what}: {value:?} names a message no catalog defines: {label}"
        );
        assert!(
            !looks_like_message_id(&label),
            "{what}: {value:?} shows a message id instead of text: {label}"
        );
        assert!(
            seen.insert(label.clone()),
            "{what}: {value:?} shares the label {label:?} with another value"
        );
    }
}

/// Labels every value in `values` with `label` and checks the result.
fn assert_labelled<T: Copy + Debug>(what: &str, values: &[T], label: impl Fn(T) -> String) {
    assert_usable_and_distinct(what, values.iter().map(|&value| (value, label(value))));
}

/// Fails unless a domain display order lists exactly the enum's variants,
/// so a picker or summary built from it cannot drop one.
fn assert_lists_every_variant<T: PartialEq + Debug>(order: &str, listed: &[T], every: &[T]) {
    assert_eq!(
        listed.len(),
        every.len(),
        "{order} must list each variant once: {listed:?} vs {every:?}"
    );
    for variant in every {
        assert!(listed.contains(variant), "{order} misses {variant:?}");
    }
}

#[test]
fn scene_roles_have_labels_and_descriptions() {
    let roles = every_variant!(SceneRole {
        Primary,
        Secondary,
        Module,
        Raw,
        Debug,
        Archive
    });

    assert_lists_every_variant("SceneRole::ALL", &SceneRole::ALL, &roles);
    assert_labelled("SceneRole label", &roles, |role| role.label());
    assert_labelled("SceneRole description", &roles, role_description);
    let unassigned = unassigned_role_label();
    assert!(
        roles.iter().all(|role| role.label() != unassigned),
        "a role must not read as unassigned"
    );
}

#[test]
fn edge_statuses_have_labels_and_tooltips() {
    let statuses = every_variant!(EdgeStatus {
        Ok,
        Warning,
        Forbidden
    });

    assert_lists_every_variant(
        "EdgeStatus::SUMMARY_ORDER",
        &EdgeStatus::SUMMARY_ORDER,
        &statuses,
    );
    assert_labelled("EdgeStatus label", &statuses, |status| status.label());
    assert_labelled("EdgeStatus tooltip", &statuses, edge_status_tooltip);
}

#[test]
fn hotkey_styles_and_leader_keys_have_labels() {
    let styles = every_variant!(SceneHotkeyStyle {
        Plain,
        Ctrl,
        Alt,
        Shift,
        Super,
        CtrlAlt,
        CtrlShift,
        Leader
    });
    let leaders = every_variant!(LeaderKey {
        Space,
        Comma,
        Semicolon,
        Backslash,
        Grave
    });

    assert_lists_every_variant("SceneHotkeyStyle::ALL", &SceneHotkeyStyle::ALL, &styles);
    assert_labelled("SceneHotkeyStyle label", &styles, |style| style.label());
    assert_lists_every_variant("LeaderKey::ALL", &LeaderKey::ALL, &leaders);
    assert_labelled("LeaderKey label", &leaders, |leader| leader.label());
}

#[test]
fn audio_scopes_mixer_modes_and_groupings_have_labels() {
    let scopes = every_variant!(AudioSourceScope {
        Global,
        ActiveScene,
        NestedScene,
        Group
    });
    let modes = every_variant!(MixerMode {
        ActiveScene,
        SelectedScene,
        PinnedScene
    });
    let groupings = every_variant!(MixerGrouping {
        Scope,
        ScenePath,
        None
    });

    assert_labelled("AudioSourceScope label", &scopes, |scope| scope.label());
    assert_lists_every_variant("MixerMode::ALL", &MixerMode::ALL, &modes);
    assert_labelled("MixerMode label", &modes, |mode| mode.label());
    assert_labelled("MixerMode description", &modes, mixer_mode_description);
    assert_lists_every_variant("MixerGrouping::ALL", &MixerGrouping::ALL, &groupings);
    assert_labelled("MixerGrouping label", &groupings, |grouping| {
        grouping.label()
    });
}

#[test]
fn preset_phases_have_labels() {
    let phases = every_variant!(PresetPhase {
        Pending,
        Running,
        Observed,
        Unchanged,
        Missing,
        Changed,
        Failed,
        Unconfirmed,
        Cancelled
    });

    assert_labelled("PresetPhase label", &phases, |phase| phase.label());
}

#[test]
fn diagnostic_severities_have_labels_and_counts() {
    let severities = every_variant!(DiagnosticSeverity {
        Info,
        Warning,
        Error
    });

    assert_lists_every_variant(
        "DiagnosticSeverity::DISPLAY_ORDER",
        &DiagnosticSeverity::DISPLAY_ORDER,
        &severities,
    );
    assert_labelled("DiagnosticSeverity label", &severities, |severity| {
        severity.label()
    });
    assert_labelled("DiagnosticSeverity count", &severities, |severity| {
        diagnostic_count_label(severity, 2)
    });
}

#[test]
fn output_kinds_and_run_states_have_labels() {
    let kinds = every_variant!(OutputKind { Stream, Record });
    let states = every_variant!(OutputRunState {
        Inactive,
        Starting,
        Active,
        Stopping,
        Reconnecting,
        Paused,
        Unknown
    });

    assert_labelled("OutputKind label", &kinds, |kind| kind.label());
    assert_labelled("OutputRunState label", &states, |state| state.label());
}

fn every_media_state() -> [MediaState; 9] {
    every_variant!(MediaState {
        None,
        Playing,
        Opening,
        Buffering,
        Paused,
        Stopped,
        Ended,
        Error,
        Unknown
    })
}

#[test]
fn media_states_have_labels() {
    assert_labelled("MediaState label", &every_media_state(), |state| {
        state.label()
    });
}

#[test]
fn observed_action_states_have_labels() {
    use ObservedActionState as State;

    let states = every_sample!(State {
        ReplayActive => [State::ReplayActive],
        ReplayInactive => [State::ReplayInactive],
        OnProgram => [State::OnProgram],
        OnPreview => [State::OnPreview],
        Ready => [State::Ready],
        Muted => [State::Muted],
        Unmuted => [State::Unmuted],
        Media => every_media_state().map(State::Media),
        FilterEnabled => [State::FilterEnabled],
        FilterDisabled => [State::FilterDisabled],
    });

    assert_labelled("ObservedActionState label", &states, |state| state.label());
}

#[test]
fn obs_statuses_have_labels() {
    let statuses = every_sample!(ObsStatus {
        Disconnected => [ObsStatus::Disconnected],
        Connecting => [ObsStatus::Connecting],
        Connected => [ObsStatus::Connected {
            obs_version: "30.2.0".into(),
        }],
        Error => [ObsStatus::Error("socket closed".into())],
    });

    assert_usable_and_distinct(
        "ObsStatus label",
        statuses.iter().map(|status| (status, status.label())),
    );
}

#[test]
fn inventory_read_warnings_have_labels() {
    use InventoryReadWarning as Warning;

    let warnings = every_sample!(Warning {
        InventoryTruncated => [Warning::InventoryTruncated],
        ContainerUnavailable => [Warning::ContainerUnavailable {
            path: "Main / Cameras".into(),
            detail: "scene removed".into(),
        }],
        VisibilityUnavailable => [Warning::VisibilityUnavailable {
            owner: "Main".into(),
            item: "Mic".into(),
            detail: "702".into(),
        }],
        RecursionStopped => [Warning::RecursionStopped {
            path: "Main / Loop".into(),
        }],
        UsagePartial => [Warning::UsagePartial {
            scenes: 40,
            items: 900,
        }],
        Omitted => [Warning::Omitted(3)],
        ReadFailed => [Warning::ReadFailed {
            detail: "connection lost".into(),
        }],
        InvalidItemId => [Warning::InvalidItemId {
            owner: "Main".into(),
            item: "Cam".into(),
            id: -1,
        }],
    });

    assert_usable_and_distinct(
        "InventoryReadWarning label",
        warnings.iter().map(|warning| (warning, warning.label())),
    );
}

#[test]
fn inventory_read_warning_counts_reach_fluent_as_numbers() {
    let partial = InventoryReadWarning::UsagePartial {
        scenes: 1,
        items: 1,
    };

    assert_eq!(
        partial.label(),
        "Usage search is partial: limited to 1 scene and 1 inspected item"
    );
}

#[test]
fn languages_have_display_names() {
    let languages = every_variant!(Language {
        System,
        En,
        EnGb,
        De,
        DeCh,
        Es,
        It,
        Pl,
        PtPt,
        Uk
    });

    assert_lists_every_variant("Language::ALL", &Language::ALL, &languages);
    assert_labelled("Language display name", &languages, language_display_name);
}

#[test]
fn activity_origins_have_labels() {
    let origins = every_variant!(ActivityOrigin {
        Requested,
        Observed,
        Failed,
        Connection
    });

    assert_lists_every_variant("ActivityOrigin::ALL", &ActivityOrigin::ALL, &origins);
    assert_labelled("ActivityOrigin label", &origins, |origin| origin.label());
}

#[test]
fn output_result_kinds_and_statuses_have_labels() {
    let kinds = every_variant!(OutputResultKind {
        ReplaySave,
        RecordingStop,
        RecordingSplit,
        RecordingChapter
    });
    let statuses = every_variant!(OutputResultStatus {
        Requested,
        Acknowledged,
        Observed,
        Failed,
        Unconfirmed
    });

    assert_lists_every_variant("OutputResultKind::ALL", &OutputResultKind::ALL, &kinds);
    assert_labelled("OutputResultKind label", &kinds, |kind| kind.label());
    assert_lists_every_variant(
        "OutputResultStatus::ALL",
        &OutputResultStatus::ALL,
        &statuses,
    );
    assert_labelled("OutputResultStatus label", &statuses, |status| {
        status.label()
    });
}

#[test]
fn health_alert_kinds_and_phases_have_labels() {
    let kinds = every_variant!(HealthAlertKind {
        AudioClipping,
        AudioSilence,
        ConnectionLost,
        EncoderOverload,
        LowDisk,
        NetworkDrops,
        RecordStopped,
        RenderOverload,
        StreamStopped
    });
    let phases = every_variant!(AlertPhase {
        Active,
        Recovering,
        Unobserved
    });
    let recorded = every_variant!(HealthPhase {
        Active,
        Recovering,
        Unobserved
    });

    assert_lists_every_variant("HealthAlertKind::ALL", &HealthAlertKind::ALL, &kinds);
    assert_labelled("HealthAlertKind title", &kinds, |kind| {
        health_alert_title(kind, Some("Mic"))
    });
    assert_labelled("AlertPhase label", &phases, |phase| phase.label());
    assert_lists_every_variant("HealthPhase::ALL", &HealthPhase::ALL, &recorded);
    assert_labelled("HealthPhase label", &recorded, |phase| phase.label());
}

#[test]
fn report_end_reasons_have_labels() {
    let _listed_exhaustively: fn(&ReportEndReason) = |reason| match reason {
        ReportEndReason::Reconnected
        | ReportEndReason::AppClosed
        | ReportEndReason::ExitRequested
        | ReportEndReason::Disconnected
        | ReportEndReason::ConnectionError
        | ReportEndReason::Other(_) => {}
    };
    let coded = [
        ReportEndReason::Reconnected,
        ReportEndReason::AppClosed,
        ReportEndReason::ExitRequested,
        ReportEndReason::Disconnected,
        ReportEndReason::ConnectionError,
    ];

    assert_lists_every_variant("ReportEndReason::CODED", &ReportEndReason::CODED, &coded);
    let mut reasons = coded.to_vec();
    reasons.push(ReportEndReason::Other("legacy free text".into()));
    assert_usable_and_distinct(
        "ReportEndReason label",
        reasons.iter().map(|reason| (reason, reason.label())),
    );
}

#[test]
fn icons_have_labels() {
    let icons = every_variant!(IconChoice {
        Camera,
        Desktop,
        Game,
        Film,
        Images,
        Television,
        Browser,
        Terminal,
        Code,
        Chat,
        Guests,
        Star,
        Alert,
        Break,
        Countdown,
        Start,
        Pause,
        Stop,
        Settings,
        Layers,
        Microphone,
        Headset,
        Headphones,
        Speaker,
        Volume,
        Music,
        Instrument,
        Radio,
        Call,
        Waveform
    });

    assert_lists_every_variant("IconChoice::ALL", &IconChoice::ALL, &icons);
    assert_eq!(ICON_CATALOGUE, IconChoice::ALL);
    assert_labelled("IconChoice label", &icons, |icon| icon.label());
    let none = no_icon_label();
    assert!(
        icons.iter().all(|icon| icon.label() != none),
        "an icon must not be labelled as no icon"
    );
}

#[test]
fn config_notices_have_labels() {
    use super::config_notice::ConfigNotice;

    let _listed_exhaustively: fn(&ConfigNotice) = |notice| match notice {
        ConfigNotice::FirstLaunch
        | ConfigNotice::ReadFailed { .. }
        | ConfigNotice::Symlinked
        | ConfigNotice::ParseFailed { .. }
        | ConfigNotice::NewerVersion { .. } => {}
    };
    let notices = [
        ConfigNotice::FirstLaunch,
        ConfigNotice::ReadFailed {
            detail: "permission denied".into(),
        },
        ConfigNotice::Symlinked,
        ConfigNotice::ParseFailed {
            detail: "eof".into(),
            backup: None,
        },
        ConfigNotice::ParseFailed {
            detail: "eof".into(),
            backup: Some("/tmp/config.json.bak".into()),
        },
        ConfigNotice::NewerVersion { version: 9 },
    ];

    assert_usable_and_distinct(
        "ConfigNotice label",
        notices.iter().map(|notice| (notice, notice.label())),
    );
}

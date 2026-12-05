//! The event-to-refresher routing table, checked without a display.
//!
//! One row per `AppEvent` variant, each checked with every page on screen.
//! The native `window::tests::refresh_plan` table checks that `apply_event`
//! runs exactly these refreshers.

use std::time::Instant;

use super::refresh_plan;
use crate::controller::event::{AppEvent, FailedOperation, OutputCommandFailureRecovery};
use crate::controller::lifecycle::SessionRetirement;
use crate::controller::state::Page;
use crate::domain::audio::mixer::MixerAudioRequest;
use crate::domain::connection::server_info::ConnectionInfo;
use crate::domain::diagnostics::observation::ObsStats;
use crate::domain::kernel::scope::ProductionScope;
use crate::domain::outputs::output::{OutputKind, OutputStatus};
use crate::domain::test_support::revision::generation;
use crate::domain::workspace::request::ThumbnailRequest;
use crate::infra::error::AppError;

const SESSION_PAGES: &[Page] = &[
    Page::Mixer,
    Page::Inventory,
    Page::Graph,
    Page::Doctor,
    Page::Sources,
];
const NO_SESSION_PAGES: &[Page] = &[
    Page::Mixer,
    Page::Inventory,
    Page::Graph,
    Page::Doctor,
    Page::Sources,
    Page::Stats,
];
const SCENE_PAGES: &[Page] = &[Page::Mixer, Page::Inventory, Page::Doctor, Page::Graph];
const GRAPH_PAGES: &[Page] = &[Page::Graph, Page::Doctor];
const MIXER: &[Page] = &[Page::Mixer];
const DOCTOR: &[Page] = &[Page::Doctor];
const STATS: &[Page] = &[Page::Stats];
const NONE: &[Page] = &[];

/// One event and the refreshers its plan names.
struct Row {
    event: AppEvent,
    /// Each of these refreshes while it is the page on screen.
    pages: &'static [Page],
    /// An open stats pop-out refreshes whichever page is on screen.
    stats_popout: bool,
}

fn row(event: AppEvent, pages: &'static [Page]) -> Row {
    Row {
        event,
        pages,
        stats_popout: false,
    }
}

fn with_stats_popout(row: Row) -> Row {
    Row {
        stats_popout: true,
        ..row
    }
}

/// The number of `AppEvent` variants.
const VARIANTS: usize = 45;

/// `event`'s variant, numbered in declaration order.
///
/// Exhaustive on purpose: a new variant does not compile until it is
/// numbered here, and then fails the coverage test until it has a row.
fn variant_index(event: &AppEvent) -> usize {
    match event {
        AppEvent::SessionRetired(_) => 0,
        AppEvent::SessionEvent { .. } => 1,
        AppEvent::WorkspaceAcknowledged { .. } => 2,
        AppEvent::CommandFailed { .. } => 3,
        AppEvent::EventsResynchronized => 4,
        AppEvent::GraphInvalidated => 5,
        AppEvent::GraphFailed(_) => 6,
        AppEvent::GraphRefreshRejected(_) => 7,
        AppEvent::ThumbnailLoaded { .. } => 8,
        AppEvent::WorkspaceMediaLoaded { .. } => 9,
        AppEvent::WorkspaceLoaded { .. } => 10,
        AppEvent::WorkspaceInvalidated => 11,
        AppEvent::WorkspaceValuesChanged => 12,
        AppEvent::StudioModeChanged(_) => 13,
        AppEvent::VirtualCameraChanged(_) => 14,
        AppEvent::WorkspaceScopeChanging => 15,
        AppEvent::WorkspaceAudioFailed(_) => 16,
        AppEvent::PresetProgress { .. } => 17,
        AppEvent::PresetRejected { .. } => 18,
        AppEvent::ReplaySaved(_) => 19,
        AppEvent::Connecting => 20,
        AppEvent::Connected(_) => 21,
        AppEvent::Disconnected => 22,
        AppEvent::SceneInventoryUpdated(_) => 23,
        AppEvent::SceneRenamed { .. } => 24,
        AppEvent::CurrentSceneChanged(_) => 25,
        AppEvent::ProfilesUpdated(_) => 26,
        AppEvent::SceneCollectionsUpdated(_) => 27,
        AppEvent::Observation { .. } => 28,
        AppEvent::ActiveAudioLoading { .. } => 29,
        AppEvent::ActiveAudioObserved { .. } => 30,
        AppEvent::MixerAudioInputsUpdated { .. } => 31,
        AppEvent::MixerAudioInputsFailed { .. } => 32,
        AppEvent::InputMuteChanged { .. } => 33,
        AppEvent::InputVolumeChanged { .. } => 34,
        AppEvent::InputLevelsUpdated { .. } => 35,
        AppEvent::RecordingStopObserved { .. } => 36,
        AppEvent::OutputReadbackFailed { .. } => 37,
        AppEvent::OutputStatusUpdated(..) => 38,
        AppEvent::OutputCommandPending(..) => 39,
        AppEvent::OutputCommandSucceeded(_) => 40,
        AppEvent::OutputCommandFailed(..) => 41,
        AppEvent::GraphUpdated(_) => 42,
        AppEvent::StatsUpdated { .. } => 43,
        AppEvent::Error(_) => 44,
    }
}

fn session_rows() -> Vec<Row> {
    vec![
        with_stats_popout(row(AppEvent::Connecting, NO_SESSION_PAGES)),
        with_stats_popout(row(AppEvent::Disconnected, NO_SESSION_PAGES)),
        with_stats_popout(row(
            AppEvent::Error(AppError::Connection("refused".into())),
            NO_SESSION_PAGES,
        )),
        with_stats_popout(row(
            AppEvent::SessionRetired(SessionRetirement {
                generation: 1,
                reason: "closed".into(),
                operations: Vec::new(),
                omitted_sessions: 0,
            }),
            NO_SESSION_PAGES,
        )),
        row(AppEvent::Connected(connection_info()), NONE),
        row(
            AppEvent::SessionEvent {
                generation: 1,
                collection: None,
                event: Box::new(AppEvent::GraphInvalidated),
            },
            NONE,
        ),
        row(
            AppEvent::Observation {
                revision: 1,
                event: Box::new(AppEvent::GraphInvalidated),
            },
            NONE,
        ),
        row(AppEvent::EventsResynchronized, NONE),
        row(command_failed(FailedOperation::Command), NONE),
        row(command_failed(FailedOperation::CollectionReadback), NONE),
    ]
}

fn scene_and_graph_rows() -> Vec<Row> {
    vec![
        row(
            AppEvent::SceneInventoryUpdated(Default::default()),
            SCENE_PAGES,
        ),
        row(
            AppEvent::SceneRenamed {
                uuid: None,
                old: "Old".into(),
                new: "New".into(),
            },
            SCENE_PAGES,
        ),
        row(
            AppEvent::SceneCollectionsUpdated(Default::default()),
            SCENE_PAGES,
        ),
        row(AppEvent::CurrentSceneChanged("Main".into()), MIXER),
        row(AppEvent::ProfilesUpdated(Default::default()), NONE),
        row(AppEvent::GraphInvalidated, GRAPH_PAGES),
        row(AppEvent::GraphUpdated(Default::default()), GRAPH_PAGES),
        row(AppEvent::GraphFailed(request_error()), GRAPH_PAGES),
        row(AppEvent::GraphRefreshRejected(request_error()), GRAPH_PAGES),
    ]
}

fn workspace_rows() -> Vec<Row> {
    vec![
        row(AppEvent::WorkspaceScopeChanging, SESSION_PAGES),
        row(
            AppEvent::WorkspaceLoaded {
                epoch: generation(1),
                sequence: generation(1),
                result_id: None,
                acknowledged: false,
                uncertain: false,
                result: Err("unavailable".into()),
                action: false,
            },
            DOCTOR,
        ),
        row(
            AppEvent::WorkspaceAcknowledged {
                epoch: generation(1),
                sequence: generation(1),
                result_id: None,
            },
            NONE,
        ),
        row(
            AppEvent::ThumbnailLoaded {
                request: ThumbnailRequest {
                    epoch: generation(1),
                    generation: generation(1),
                    scope: ProductionScope {
                        endpoint: "fixture:4455".into(),
                        collection: "Fixture".into(),
                    },
                    scene: "Main".into(),
                },
                result: Err("unavailable".into()),
            },
            NONE,
        ),
        row(
            AppEvent::WorkspaceMediaLoaded {
                epoch: generation(1),
                sequence: generation(1),
                input: "Clip".into(),
                result: Err("unavailable".into()),
            },
            NONE,
        ),
        row(AppEvent::WorkspaceInvalidated, NONE),
        row(AppEvent::WorkspaceValuesChanged, NONE),
        row(AppEvent::StudioModeChanged(true), NONE),
        row(AppEvent::VirtualCameraChanged(Some(true)), NONE),
        row(AppEvent::WorkspaceAudioFailed("unavailable".into()), NONE),
        row(
            AppEvent::PresetProgress {
                epoch: generation(1),
                run: generation(1),
                index: 0,
                outcome: Default::default(),
            },
            NONE,
        ),
        row(
            AppEvent::PresetRejected {
                epoch: generation(1),
                run: generation(1),
            },
            NONE,
        ),
        row(AppEvent::ReplaySaved("/tmp/replay.mkv".into()), NONE),
    ]
}

fn audio_rows() -> Vec<Row> {
    vec![
        row(AppEvent::ActiveAudioLoading { scene: None }, MIXER),
        row(
            AppEvent::ActiveAudioObserved {
                scene: None,
                result: Ok(Vec::new()),
            },
            MIXER,
        ),
        row(
            AppEvent::MixerAudioInputsUpdated {
                request: mixer_request(),
                inputs: Vec::new(),
            },
            MIXER,
        ),
        row(
            AppEvent::MixerAudioInputsFailed {
                request: mixer_request(),
                message: "unavailable".into(),
            },
            MIXER,
        ),
        row(
            AppEvent::InputMuteChanged {
                input: "Mic".into(),
                muted: true,
            },
            NONE,
        ),
        row(
            AppEvent::InputVolumeChanged {
                input: "Mic".into(),
                volume_mul: 0.5,
                volume_db: -6.0,
            },
            NONE,
        ),
        row(
            AppEvent::InputLevelsUpdated {
                levels: Vec::new(),
                observed_at: Instant::now(),
            },
            NONE,
        ),
    ]
}

fn output_and_stats_rows() -> Vec<Row> {
    let kind = OutputKind::Record;
    vec![
        row(
            AppEvent::RecordingStopObserved {
                path: "/tmp/take.mkv".into(),
                command_at: Instant::now(),
            },
            NONE,
        ),
        row(
            AppEvent::OutputReadbackFailed {
                kind,
                error: request_error(),
                observed_at: Instant::now(),
            },
            NONE,
        ),
        row(
            AppEvent::OutputStatusUpdated(kind, OutputStatus::active(), Instant::now()),
            NONE,
        ),
        row(
            AppEvent::OutputCommandPending(kind, OutputStatus::active(), Instant::now()),
            NONE,
        ),
        row(AppEvent::OutputCommandSucceeded(kind), NONE),
        row(
            AppEvent::OutputCommandFailed(
                kind,
                OutputCommandFailureRecovery::outcome_unknown("timed out".into()),
            ),
            NONE,
        ),
        with_stats_popout(row(stats_updated(), STATS)),
    ]
}

fn routing_table() -> Vec<Row> {
    [
        session_rows(),
        scene_and_graph_rows(),
        workspace_rows(),
        audio_rows(),
        output_and_stats_rows(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn command_failed(operation: FailedOperation) -> AppEvent {
    AppEvent::CommandFailed {
        operation,
        error: request_error(),
    }
}

fn request_error() -> AppError {
    AppError::Request("fixture".into())
}

fn connection_info() -> ConnectionInfo {
    ConnectionInfo {
        connection_id: "fixture".into(),
        endpoint: "fixture:4455".into(),
        obs_version: "fixture".into(),
        websocket_version: "5".into(),
        capabilities: Default::default(),
        supported_image_formats: Vec::new(),
    }
}

fn mixer_request() -> MixerAudioRequest {
    MixerAudioRequest {
        id: generation(1),
        scope_epoch: generation(1),
        scene: "Main".into(),
    }
}

fn stats_updated() -> AppEvent {
    AppEvent::StatsUpdated {
        observed_at: Instant::now(),
        stats: ObsStats {
            configured_fps: Some(60.0),
            active_fps: 60.0,
            disk_space_mb: None,
            cpu_usage_percent: 1.0,
            memory_usage_mb: 100.0,
            average_frame_render_time_ms: 1.0,
            render_skipped_frames: 0,
            render_total_frames: 60,
            output_skipped_frames: 0,
            output_total_frames: 60,
        },
        bitrate_kbps: None,
        stream: None,
    }
}

#[test]
fn the_table_has_a_row_for_every_event_variant() {
    let mut rows_per_variant = [0_usize; VARIANTS];
    for row in routing_table() {
        rows_per_variant[variant_index(&row.event)] += 1;
    }
    let missing: Vec<usize> = (0..VARIANTS)
        .filter(|&index| rows_per_variant[index] == 0)
        .collect();
    assert!(missing.is_empty(), "variants without a row: {missing:?}");
}

#[test]
fn each_event_refreshes_only_its_pages_while_they_are_on_screen() {
    for row in routing_table() {
        let plan = refresh_plan(&row.event);
        for current in Page::ALL {
            assert_eq!(
                plan.visible_page(current),
                row.pages.contains(&current).then_some(current),
                "{:?} with {current:?} on screen",
                row.event
            );
        }
        assert_eq!(
            plan.reaches_stats_popout(),
            row.stats_popout,
            "{:?} and an open stats pop-out",
            row.event
        );
    }
}

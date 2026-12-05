//! Which page refreshers each event reaches, as a table.
//!
//! `apply_event` refreshes only the page on screen, so each row is checked
//! with every page current in turn. Rows cover the events whose routing does
//! not wait on a registry write or a reducer verdict.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use crate::controller::event::{AppEvent, FailedOperation};
use crate::controller::state::Page;
use crate::controller::test_support::deps::NoPassword;
use crate::domain::connection::status::ObsStatus;
use crate::domain::diagnostics::observation::ObsStats;
use crate::domain::outputs::output::{OutputKind, OutputStatus};
use crate::domain::program::scene::{Scene, SceneInventory};
use crate::infra::clock::Now;
use crate::infra::error::AppError;
use crate::ui::navigation::NavigationContext;
use crate::ui::sidebar::{self, HeaderSelectors};
use crate::ui::widgets::status_bar;
use crate::ui::window::{add_pages, apply_event, EventUiContext, PageRefreshers, WindowSources};

type CallLog = Rc<RefCell<Vec<&'static str>>>;

const STATS_POPOUT: &str = "stats pop-out";

/// Pages that show the OBS session: a session or collection change reaches them.
const SESSION_PAGES: &[Page] = &[
    Page::Mixer,
    Page::Inventory,
    Page::Graph,
    Page::Doctor,
    Page::Sources,
];
/// The session pages plus Stats: what losing the session clears.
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
const STATS: &[Page] = &[Page::Stats];
const NONE: &[Page] = &[];

/// One event and the refreshers it reaches.
struct Route {
    name: &'static str,
    event: fn() -> AppEvent,
    /// Each of these refreshes while it is the page on screen.
    pages: &'static [Page],
    /// An open stats pop-out refreshes whichever page is on screen.
    stats_popout: bool,
}

const fn route(name: &'static str, event: fn() -> AppEvent, pages: &'static [Page]) -> Route {
    Route {
        name,
        event,
        pages,
        stats_popout: false,
    }
}

const fn with_stats_popout(route: Route) -> Route {
    Route {
        stats_popout: true,
        ..route
    }
}

fn routes() -> [Route; 25] {
    [
        with_stats_popout(route(
            "Connecting",
            || AppEvent::Connecting,
            NO_SESSION_PAGES,
        )),
        with_stats_popout(route(
            "Disconnected",
            || AppEvent::Disconnected,
            NO_SESSION_PAGES,
        )),
        with_stats_popout(route(
            "Error",
            || AppEvent::Error(AppError::Connection("refused".into())),
            NO_SESSION_PAGES,
        )),
        route(
            "WorkspaceScopeChanging",
            || AppEvent::WorkspaceScopeChanging,
            SESSION_PAGES,
        ),
        route(
            "CommandFailed(CollectionReadback)",
            || command_failed(FailedOperation::CollectionReadback),
            SESSION_PAGES,
        ),
        route(
            "CommandFailed(Command)",
            || command_failed(FailedOperation::Command),
            NONE,
        ),
        route(
            "SceneInventoryUpdated",
            || AppEvent::SceneInventoryUpdated(main_inventory()),
            SCENE_PAGES,
        ),
        route(
            "CurrentSceneChanged",
            || AppEvent::CurrentSceneChanged("Main".into()),
            MIXER,
        ),
        route(
            "ActiveAudioLoading(current scene)",
            || AppEvent::ActiveAudioLoading {
                scene: Some("Main".into()),
            },
            MIXER,
        ),
        route(
            "ActiveAudioLoading(another scene)",
            || AppEvent::ActiveAudioLoading {
                scene: Some("Other".into()),
            },
            NONE,
        ),
        route(
            "ActiveAudioObserved",
            || AppEvent::ActiveAudioObserved {
                scene: Some("Main".into()),
                result: Ok(Vec::new()),
            },
            MIXER,
        ),
        route(
            "GraphInvalidated",
            || AppEvent::GraphInvalidated,
            GRAPH_PAGES,
        ),
        route(
            "GraphUpdated",
            || AppEvent::GraphUpdated(Default::default()),
            GRAPH_PAGES,
        ),
        route(
            "GraphFailed",
            || AppEvent::GraphFailed(AppError::Request("graph".into())),
            GRAPH_PAGES,
        ),
        route(
            "GraphRefreshRejected",
            || AppEvent::GraphRefreshRejected(AppError::Request("graph".into())),
            GRAPH_PAGES,
        ),
        with_stats_popout(route("StatsUpdated", stats_updated, STATS)),
        route(
            "InputMuteChanged",
            || AppEvent::InputMuteChanged {
                input: "Mic".into(),
                muted: true,
            },
            NONE,
        ),
        route(
            "InputVolumeChanged",
            || AppEvent::InputVolumeChanged {
                input: "Mic".into(),
                volume_mul: 0.5,
                volume_db: -6.0,
            },
            NONE,
        ),
        route(
            "InputLevelsUpdated",
            || AppEvent::InputLevelsUpdated {
                levels: Vec::new(),
                observed_at: Instant::now(),
            },
            NONE,
        ),
        route(
            "ProfilesUpdated",
            || AppEvent::ProfilesUpdated(Default::default()),
            NONE,
        ),
        route(
            "WorkspaceValuesChanged",
            || AppEvent::WorkspaceValuesChanged,
            NONE,
        ),
        route(
            "StudioModeChanged",
            || AppEvent::StudioModeChanged(true),
            NONE,
        ),
        route(
            "VirtualCameraChanged",
            || AppEvent::VirtualCameraChanged(Some(true)),
            NONE,
        ),
        route(
            "EventsResynchronized",
            || AppEvent::EventsResynchronized,
            NONE,
        ),
        route(
            "OutputStatusUpdated",
            || {
                AppEvent::OutputStatusUpdated(
                    OutputKind::Stream,
                    OutputStatus::active(),
                    Instant::now(),
                )
            },
            NONE,
        ),
    ]
}

fn command_failed(operation: FailedOperation) -> AppEvent {
    AppEvent::CommandFailed {
        operation,
        error: AppError::Request("fixture".into()),
    }
}

fn main_inventory() -> SceneInventory {
    SceneInventory {
        scenes: vec![Scene {
            uuid: None,
            id: "Main".into(),
        }],
        current_id: Some("Main".into()),
        previous_id: None,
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

/// The log entry `page`'s refresher writes; Live has none.
fn refresher_name(page: Page) -> Option<&'static str> {
    match page {
        Page::Live => None,
        Page::Sources => Some("sources"),
        Page::Mixer => Some("mixer"),
        Page::Graph => Some("graph"),
        Page::Inventory => Some("inventory"),
        Page::Doctor => Some("doctor"),
        Page::Settings => Some("settings"),
        Page::Help => Some("help"),
        Page::Stats => Some("stats"),
    }
}

/// `refreshers` with every page refresher, and an open stats pop-out,
/// replaced by one that writes its name to `log`.
fn recording(refreshers: PageRefreshers, log: &CallLog) -> PageRefreshers {
    let logger = |page: Page| -> Rc<dyn Fn()> {
        let log = log.clone();
        let name = refresher_name(page).expect("Live has no refresher");
        Rc::new(move || log.borrow_mut().push(name))
    };
    let popout_log = log.clone();
    let popout: Rc<dyn Fn()> = Rc::new(move || popout_log.borrow_mut().push(STATS_POPOUT));
    PageRefreshers {
        stats: logger(Page::Stats),
        stats_popout: Rc::new(RefCell::new(Some(popout))),
        mixer: logger(Page::Mixer),
        graph: logger(Page::Graph),
        inventory: logger(Page::Inventory),
        doctor: logger(Page::Doctor),
        settings: logger(Page::Settings),
        help: logger(Page::Help),
        sources: logger(Page::Sources),
        ..refreshers
    }
}

/// A connected session on collection "Fixture" with program scene "Main".
fn seed_session(nav: &NavigationContext, current_page: Page) {
    let mut state = nav.state.borrow_mut();
    state.obs_status = ObsStatus::Connected {
        obs_version: "fixture".into(),
    };
    state.scene_collections.current = Some("Fixture".into());
    state.scene_inventory = main_inventory();
    state.set_page(current_page);
}

fn expected_log(route: &Route, current_page: Page) -> Vec<&'static str> {
    let mut log: Vec<&'static str> = refresher_name(current_page)
        .filter(|_| route.pages.contains(&current_page))
        .into_iter()
        .collect();
    if route.stats_popout {
        log.push(STATS_POPOUT);
    }
    log
}

#[test]
#[ignore = "requires a disposable GTK display; synthetic OBS events"]
fn native_each_event_refreshes_only_its_pages_while_they_are_on_screen() {
    crate::ui::native_test!(|| {
        let (nav, stack, _runtime, _events) = crate::ui::test_support::navigation();
        let mut sources = WindowSources::default();
        let (live, refreshers) = add_pages(&stack, &nav, &mut sources, Arc::new(NoPassword));
        let log = CallLog::default();
        let (_, _, sidebar_controls) = sidebar::build(&nav);
        let ui = EventUiContext {
            live,
            toast: adw::ToastOverlay::new(),
            refreshers: recording(refreshers, &log),
            header_selectors: HeaderSelectors::build(&nav),
            sidebar_controls,
            streaming_chrome: Rc::new(RefCell::new(None)),
            status_bar: status_bar::build(),
        };

        for route in routes() {
            for current_page in Page::ALL {
                seed_session(&nav, current_page);
                log.borrow_mut().clear();
                apply_event(&nav, (route.event)(), Some(&ui), Now::capture());
                assert_eq!(
                    *log.borrow(),
                    expected_log(&route, current_page),
                    "{} with {current_page:?} on screen",
                    route.name
                );
            }
        }
    });
}

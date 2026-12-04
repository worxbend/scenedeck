//! Which page refreshers an event runs.
//!
//! `apply_event` takes its page list from here instead of naming pages in
//! each arm, so the routing is a pure function of the event that a headless
//! test can list in full.

use crate::controller::event::AppEvent;
use crate::controller::state::Page;

/// The page refreshers an event runs once its reducer has accepted it.
///
/// Only the page on screen is refreshed: a hidden page redraws from its own
/// `map` handler when the operator returns to it. An open stats pop-out has
/// no page, so a plan that reaches it refreshes it whatever is on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct RefreshPlan {
    pages: &'static [Page],
    stats_popout: bool,
}

/// Every page that shows the OBS session: a scope change reaches them all.
const SESSION_VIEWS: RefreshPlan = RefreshPlan::pages(&[
    Page::Mixer,
    Page::Inventory,
    Page::Graph,
    Page::Doctor,
    Page::Sources,
]);
/// Losing the session also clears the stats, embedded or popped out.
const NO_SESSION: RefreshPlan = RefreshPlan {
    pages: &[
        Page::Mixer,
        Page::Inventory,
        Page::Graph,
        Page::Doctor,
        Page::Sources,
        Page::Stats,
    ],
    stats_popout: true,
};
/// The pages drawn from the scene inventory and the scene registry.
const SCENE_VIEWS: RefreshPlan =
    RefreshPlan::pages(&[Page::Mixer, Page::Inventory, Page::Doctor, Page::Graph]);
/// The pages drawn from the scene graph.
const TOPOLOGY: RefreshPlan = RefreshPlan::pages(&[Page::Graph, Page::Doctor]);
const MIXER: RefreshPlan = RefreshPlan::pages(&[Page::Mixer]);
const DOCTOR: RefreshPlan = RefreshPlan::pages(&[Page::Doctor]);
const STATS: RefreshPlan = RefreshPlan {
    pages: &[Page::Stats],
    stats_popout: true,
};
const NONE: RefreshPlan = RefreshPlan::pages(&[]);

impl RefreshPlan {
    const fn pages(pages: &'static [Page]) -> Self {
        Self {
            pages,
            stats_popout: false,
        }
    }

    /// The page to refresh while `current` is on screen, if any.
    pub(super) fn visible_page(self, current: Page) -> Option<Page> {
        self.pages.contains(&current).then_some(current)
    }

    /// Whether an open stats pop-out refreshes too.
    pub(super) fn reaches_stats_popout(self) -> bool {
        self.stats_popout
    }
}

/// The refreshers `event` runs if its reducer accepts it.
///
/// Exhaustive on purpose: a new `AppEvent` variant does not compile until
/// it is routed here.
pub(super) fn refresh_plan(event: &AppEvent) -> RefreshPlan {
    match event {
        AppEvent::SessionRetired(_)
        | AppEvent::Connecting
        | AppEvent::Disconnected
        | AppEvent::Error(_) => NO_SESSION,
        AppEvent::WorkspaceScopeChanging => SESSION_VIEWS,
        AppEvent::SceneInventoryUpdated(_)
        | AppEvent::SceneRenamed { .. }
        | AppEvent::SceneCollectionsUpdated(_) => SCENE_VIEWS,
        AppEvent::GraphInvalidated
        | AppEvent::GraphUpdated(_)
        | AppEvent::GraphFailed(_)
        | AppEvent::GraphRefreshRejected(_) => TOPOLOGY,
        AppEvent::CurrentSceneChanged(_)
        | AppEvent::ActiveAudioLoading { .. }
        | AppEvent::ActiveAudioObserved { .. }
        | AppEvent::MixerAudioInputsUpdated { .. }
        | AppEvent::MixerAudioInputsFailed { .. } => MIXER,
        AppEvent::WorkspaceLoaded { .. } => DOCTOR,
        AppEvent::StatsUpdated { .. } => STATS,
        // Envelopes, and a failed collection readback, apply another event,
        // and that event routes itself.
        AppEvent::SessionEvent { .. }
        | AppEvent::Observation { .. }
        | AppEvent::CommandFailed { .. } => NONE,
        // Mute and volume echoes patch one Mixer row in place rather than
        // rebuilding the page.
        AppEvent::InputMuteChanged { .. } | AppEvent::InputVolumeChanged { .. } => NONE,
        AppEvent::WorkspaceAcknowledged { .. }
        | AppEvent::EventsResynchronized
        | AppEvent::ThumbnailLoaded { .. }
        | AppEvent::WorkspaceMediaLoaded { .. }
        | AppEvent::WorkspaceInvalidated
        | AppEvent::WorkspaceValuesChanged
        | AppEvent::StudioModeChanged(_)
        | AppEvent::VirtualCameraChanged(_)
        | AppEvent::WorkspaceAudioFailed(_)
        | AppEvent::PresetProgress { .. }
        | AppEvent::PresetRejected { .. }
        | AppEvent::ReplaySaved(_)
        | AppEvent::Connected(_)
        | AppEvent::ProfilesUpdated(_)
        | AppEvent::InputLevelsUpdated { .. }
        | AppEvent::RecordingStopObserved { .. }
        | AppEvent::OutputReadbackFailed { .. }
        | AppEvent::OutputStatusUpdated(..)
        | AppEvent::OutputCommandPending(..)
        | AppEvent::OutputCommandSucceeded(_)
        | AppEvent::OutputCommandFailed(..) => NONE,
    }
}

#[cfg(test)]
mod tests;

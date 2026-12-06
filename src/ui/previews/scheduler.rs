//! Which visible scene is due for a still. No widgets.

use crate::domain::{kernel::identity::SceneName, workspace::request::ThumbnailRequest};
use std::{
    collections::{HashMap, HashSet},
    time::{Duration, Instant},
};

/// Minimum gap between capture starts.
pub(super) const INTERVAL: Duration = Duration::from_millis(500);
/// How long one capture may stay in flight before it is abandoned.
///
/// This is the unanswered-request timeout, not the healthy refresh gap.
const PENDING_LIMIT: Duration = Duration::from_secs(3);
/// How long a scene that produced a still waits before another capture.
const HEALTHY_GAP: Duration = Duration::from_secs(3);
/// How long a scene that failed waits before another capture.
const FAILURE_GAP: Duration = Duration::from_secs(15);

/// Program and Preview outrank an equal-age card that is neither.
#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum CapturePriority {
    Program,
    Other,
}

pub(super) struct DueScene<'a> {
    pub(super) scene: &'a SceneName,
    pub(super) rank: CapturePriority,
}

#[derive(Default)]
pub(super) struct PreviewScheduler {
    pub(super) pending: Option<(ThumbnailRequest, Instant)>,
    pub(super) last_request: Option<Instant>,
    attempts: HashMap<SceneName, Instant>,
    failures: HashSet<SceneName>,
}

impl PreviewScheduler {
    pub(super) fn clear(&mut self) {
        self.pending = None;
        self.last_request = None;
        self.attempts.clear();
        self.failures.clear();
    }

    pub(super) fn in_flight(&self, now: Instant) -> bool {
        self.pending
            .as_ref()
            .is_some_and(|(_, started)| now.saturating_duration_since(*started) < PENDING_LIMIT)
    }

    /// Abandon an in-flight capture that has waited out the pending limit.
    ///
    /// The scene backs off as a failure. A capture still inside the limit
    /// stays pending.
    pub(super) fn take_expired(&mut self, now: Instant) -> bool {
        let expired = self
            .pending
            .as_ref()
            .is_some_and(|(_, started)| now.saturating_duration_since(*started) >= PENDING_LIMIT);
        if !expired {
            return false;
        }
        if let Some((request, _)) = self.pending.take() {
            self.failures.insert(request.scene);
        }
        true
    }

    pub(super) fn cooling_down(&self, now: Instant) -> bool {
        self.last_request
            .is_some_and(|started| now.saturating_duration_since(started) < INTERVAL)
    }

    pub(super) fn retain(&mut self, live: impl Fn(&SceneName) -> bool) {
        self.attempts.retain(|scene, _| live(scene));
        self.failures.retain(|scene| live(scene));
    }

    /// Oldest attempt first. Program/Preview wins when the ages match.
    pub(super) fn next<'a>(
        &self,
        visible: &'a [DueScene<'a>],
        now: Instant,
    ) -> Option<&'a SceneName> {
        visible
            .iter()
            .filter(|card| self.due(card.scene, now))
            .min_by_key(|card| {
                (
                    self.attempts.get(card.scene).copied(),
                    card.rank != CapturePriority::Program,
                )
            })
            .map(|card| card.scene)
    }

    pub(super) fn begin(&mut self, request: ThumbnailRequest, now: Instant) {
        self.attempts.insert(request.scene.clone(), now);
        self.last_request = Some(now);
        self.pending = Some((request, now));
    }

    pub(super) fn is_pending(&self, request: &ThumbnailRequest) -> bool {
        self.pending.as_ref().map(|(pending, _)| pending) == Some(request)
    }

    pub(super) fn clear_pending(&mut self) {
        self.pending = None;
    }

    pub(super) fn note_loaded(&mut self, scene: &SceneName) {
        self.failures.remove(scene);
    }

    pub(super) fn note_failed(&mut self, scene: &SceneName) {
        self.failures.insert(scene.clone());
    }

    fn due(&self, scene: &SceneName, now: Instant) -> bool {
        let gap = if self.failures.contains(scene) {
            FAILURE_GAP
        } else {
            HEALTHY_GAP
        };
        self.attempts
            .get(scene)
            .is_none_or(|started| now.saturating_duration_since(*started) >= gap)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{kernel::scope::ProductionScope, revision::Generation};

    fn scene(name: &str) -> SceneName {
        name.into()
    }

    fn request(name: &str) -> ThumbnailRequest {
        ThumbnailRequest {
            epoch: Generation::default(),
            generation: Generation::default(),
            scope: ProductionScope::default(),
            scene: scene(name),
        }
    }

    fn card<'a>(scene: &'a SceneName, rank: CapturePriority) -> DueScene<'a> {
        DueScene { scene, rank }
    }

    fn chosen(
        scheduler: &PreviewScheduler,
        visible: &[DueScene<'_>],
        now: Instant,
    ) -> Option<String> {
        scheduler
            .next(visible, now)
            .map(|scene| scene.as_str().to_string())
    }

    #[test]
    fn program_wins_an_equal_age_first_pass() {
        let scheduler = PreviewScheduler::default();
        let program = scene("Program");
        let other = scene("Other");
        let visible = [
            card(&other, CapturePriority::Other),
            card(&program, CapturePriority::Program),
        ];
        assert_eq!(
            chosen(&scheduler, &visible, Instant::now()).as_deref(),
            Some("Program")
        );
    }

    #[test]
    fn the_older_attempt_wins_over_program() {
        let mut scheduler = PreviewScheduler::default();
        let now = Instant::now();
        scheduler.begin(request("Other"), now);
        scheduler.clear_pending();
        scheduler.begin(request("Program"), now + Duration::from_secs(1));
        scheduler.clear_pending();
        let program = scene("Program");
        let other = scene("Other");
        let visible = [
            card(&program, CapturePriority::Program),
            card(&other, CapturePriority::Other),
        ];
        assert_eq!(
            chosen(&scheduler, &visible, now + Duration::from_secs(4)).as_deref(),
            Some("Other")
        );
    }

    #[test]
    fn a_failure_backs_off_without_holding_a_healthy_scene() {
        let mut scheduler = PreviewScheduler::default();
        let now = Instant::now();
        scheduler.begin(request("Bad"), now);
        scheduler.clear_pending();
        scheduler.note_failed(&scene("Bad"));
        let bad = scene("Bad");
        let fresh = scene("Fresh");
        let visible = [
            card(&bad, CapturePriority::Other),
            card(&fresh, CapturePriority::Other),
        ];
        assert_eq!(
            chosen(&scheduler, &visible, now + Duration::from_secs(1)).as_deref(),
            Some("Fresh")
        );
        assert_eq!(
            chosen(
                &scheduler,
                &[card(&bad, CapturePriority::Other)],
                now + Duration::from_secs(14)
            ),
            None
        );
        assert_eq!(
            chosen(
                &scheduler,
                &[card(&bad, CapturePriority::Other)],
                now + Duration::from_secs(15)
            )
            .as_deref(),
            Some("Bad")
        );
    }

    #[test]
    fn an_in_flight_capture_expires_into_a_failure() {
        let mut scheduler = PreviewScheduler::default();
        let now = Instant::now();
        scheduler.begin(request("Held"), now);
        assert!(scheduler.in_flight(now + Duration::from_secs(2)));
        assert!(!scheduler.take_expired(now + Duration::from_secs(2)));
        assert!(scheduler.take_expired(now + PENDING_LIMIT));
        assert!(scheduler.pending.is_none());
        let held = scene("Held");
        assert_eq!(
            chosen(
                &scheduler,
                &[card(&held, CapturePriority::Other)],
                now + PENDING_LIMIT
            ),
            None
        );
    }

    #[test]
    fn starts_stay_at_least_one_interval_apart() {
        let mut scheduler = PreviewScheduler::default();
        let now = Instant::now();
        scheduler.begin(request("One"), now);
        assert!(scheduler.cooling_down(now + Duration::from_millis(499)));
        assert!(!scheduler.cooling_down(now + INTERVAL));
    }

    #[test]
    fn retain_forgets_scenes_that_left_the_grid() {
        let mut scheduler = PreviewScheduler::default();
        let now = Instant::now();
        scheduler.begin(request("Gone"), now);
        scheduler.clear_pending();
        scheduler.note_failed(&scene("Gone"));
        scheduler.retain(|scene| scene.as_str() != "Gone");
        let gone = scene("Gone");
        assert_eq!(
            chosen(
                &scheduler,
                &[card(&gone, CapturePriority::Other)],
                now + Duration::from_secs(1)
            )
            .as_deref(),
            Some("Gone")
        );
    }
}

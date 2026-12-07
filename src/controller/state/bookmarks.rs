//! Local bookmark admission; recording evidence is sampled, never extrapolated.

use std::time::Instant;

use super::AppState;
use crate::domain::{
    outputs::output::{OutputRunState, OutputStatus},
    reporting::{
        bookmark::{
            Bookmark, RecordingTime, BOOKMARK_LIMIT, NAME_POLICY, RECORDING_SAMPLE_MAX_AGE,
        },
        observation_session::ObservationSession,
    },
};
use crate::infra::clock::Now;
use crate::storage::bookmarks::BookmarkArchive;

#[derive(Debug, Clone, Default)]
pub(crate) struct BookmarksState {
    pub archive: BookmarkArchive,
    session: Option<ObservationSession>,
    pub load_error: Option<String>,
    pub loading: bool,
    pub revision: u64,
    /// Bumps when the archive itself changes. The open report skips an id walk
    /// while this value, the session number, and the session epoch still match.
    pub(super) archive_revision: u64,
    pub saved_revision: u64,
    pub pending: usize,
    pub save_error: Option<String>,
    pub failed_revision: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BookmarkError {
    Unavailable,
    InvalidName,
    Full,
}

impl BookmarksState {
    pub fn session_context(&self) -> Option<ObservationSession> {
        self.session
    }

    pub fn begin_session(&mut self, now: Now) {
        let mut session = ObservationSession::open(now);
        if self.load_error.is_none() {
            if let Some(next) = self.archive.next_session.checked_add(1) {
                if let Some(numbered) = session.numbered(self.archive.next_session) {
                    session = numbered;
                }
                self.archive.next_session = next;
                self.note_archive_edit();
            }
        }
        self.session = Some(session);
    }

    pub fn end_session(&mut self) {
        self.session = None;
    }

    pub fn rename(&mut self, id: u64, name: &str) -> bool {
        if self.load_error.is_some() {
            return false;
        }
        let Some(name) = NAME_POLICY.admit(name) else {
            return false;
        };
        let Some(entry) = self.archive.entries.iter_mut().find(|entry| entry.id == id) else {
            return false;
        };
        entry.name = name.to_owned();
        self.note_archive_edit();
        true
    }

    pub fn remove(&mut self, id: u64) -> bool {
        if self.load_error.is_some() {
            return false;
        }
        let before = self.archive.entries.len();
        self.archive.entries.retain(|entry| entry.id != id);
        let removed = self.archive.entries.len() != before;
        if removed {
            self.note_archive_edit();
        }
        removed
    }

    fn note_archive_edit(&mut self) {
        self.archive_revision = self.archive_revision.saturating_add(1);
    }

    pub(super) fn bookmark_sync_key(&self, session: ObservationSession) -> (u64, u64, u64) {
        (
            self.archive_revision,
            session.persisted_number(),
            session.epoch(),
        )
    }

    pub(super) fn ids_for(&self, session: ObservationSession) -> Vec<u64> {
        let number = session.persisted_number();
        let epoch = session.epoch();
        self.archive
            .entries
            .iter()
            .filter(|note| note.session_id == number && note.session_started_unix_ms == epoch)
            .map(|note| note.id)
            .collect()
    }
}

impl AppState {
    pub(super) fn commit_record_status(&mut self, status: OutputStatus, now: Instant) {
        super::update_active_since(status.active, &mut self.record_active_since, now);
        self.record_status = status;
    }

    /// Load failure leaves the original file untouched and local edits disabled.
    pub fn load_bookmarks(&mut self, result: Result<BookmarkArchive, String>, now: Now) {
        self.bookmarks.loading = false;
        match result {
            Ok(archive) => {
                self.bookmarks.archive = archive;
                self.bookmarks.note_archive_edit();
                self.bookmarks.load_error = None;
                if self.obs_status.is_connected() {
                    let session = self.bookmarks.session.map(ObservationSession::started);
                    self.bookmarks.begin_session(session.unwrap_or(now));
                }
            }
            Err(error) => self.bookmarks.load_error = Some(error),
        }
    }

    pub fn capture_bookmark(&mut self, name: &str, now: Now) -> Result<u64, BookmarkError> {
        let Now { instant, unix_ms } = now;
        let Some(name) = NAME_POLICY.admit(name) else {
            return Err(BookmarkError::InvalidName);
        };
        let Some(session) = self.bookmarks.session else {
            return Err(BookmarkError::Unavailable);
        };
        if session.generation().is_none()
            || !self.obs_status.is_connected()
            || self.bookmarks.load_error.is_some()
        {
            return Err(BookmarkError::Unavailable);
        }
        let (Some(connection_id), Some(endpoint)) = (
            &self.connected_connection_id,
            self.scope.connected_endpoint(),
        ) else {
            return Err(BookmarkError::Unavailable);
        };
        if self.bookmarks.archive.entries.len() >= BOOKMARK_LIMIT {
            return Err(BookmarkError::Full);
        }
        let id = self.bookmarks.archive.next_id;
        let Some(next_id) = id.checked_add(1) else {
            return Err(BookmarkError::Full);
        };
        let recording = self
            .record_observed_at
            .and_then(|at| instant.checked_duration_since(at))
            .filter(|age| *age <= RECORDING_SAMPLE_MAX_AGE && !self.workspace.pending)
            .map(|age| {
                match (
                    self.record_status.active,
                    self.record_status.state,
                    self.record_status.duration_ms,
                ) {
                    (
                        true,
                        state @ (OutputRunState::Active | OutputRunState::Paused),
                        Some(duration_ms),
                    ) => RecordingTime::Observed {
                        duration_ms,
                        paused: state == OutputRunState::Paused,
                        age_ms: age.as_millis() as u64,
                    },
                    (false, OutputRunState::Inactive, _) => RecordingTime::Inactive,
                    _ => RecordingTime::Unavailable,
                }
            })
            .unwrap_or(RecordingTime::Unavailable);
        self.bookmarks.archive.entries.push(Bookmark {
            id,
            name: name.to_owned(),
            created_unix_ms: unix_ms,
            session_id: session.persisted_number(),
            session_started_unix_ms: session.epoch(),
            session_elapsed_ms: instant
                .saturating_duration_since(session.started_at())
                .as_millis()
                .min(u64::MAX as u128) as u64,
            connection_id: connection_id.as_str().to_owned(),
            endpoint: endpoint.to_owned(),
            collection: self.scope.current_collection().map(String::from),
            scene: self.scene_inventory.current_id.clone().map(String::from),
            recording,
        });
        self.bookmarks.archive.next_id = next_id;
        self.bookmarks.note_archive_edit();
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::connection::status::ObsStatus;
    use crate::{
        controller::event::AppEvent,
        domain::outputs::output::{OutputKind, OutputStatus},
    };
    use std::time::{Duration, Instant};

    fn connected(start: Now) -> AppState {
        let mut state = crate::controller::test_support::state::app_state();
        state.obs_status = ObsStatus::Connected {
            obs_version: "fixture".into(),
        };
        state.connected_connection_id = Some("podcast".into());
        state.scope.connect("localhost:4455".into());
        state.scope.set_collection(Some("Interview"));
        state.scene_inventory.current_id = Some("Camera".into());
        state.bookmarks.begin_session(start);
        state
    }

    fn observe(state: &mut AppState, at: Instant, run: OutputRunState, duration_ms: Option<u64>) {
        state.apply_output_event(
            &AppEvent::OutputStatusUpdated(
                OutputKind::Record,
                OutputStatus {
                    active: true,
                    state: run,
                    duration_ms,
                    ..OutputStatus::new(true, run)
                },
                at,
            ),
            Now::fixture(1_000),
        );
    }

    #[test]
    fn bookmarks_keep_session_time_separate_from_paused_stale_and_restarted_output_time() {
        let start = Now::fixture(1_000);
        let mut state = connected(start);
        observe(
            &mut state,
            start.instant,
            OutputRunState::Active,
            Some(10_000),
        );
        state.workspace.dirty = false;
        let activity = state.workspace.activity.entries.len();
        observe(
            &mut state,
            start.instant + Duration::from_secs(1),
            OutputRunState::Active,
            Some(11_000),
        );
        assert!(
            !state.workspace.dirty,
            "clock ticks are not output state changes"
        );
        assert_eq!(state.workspace.activity.entries.len(), activity);
        observe(
            &mut state,
            start.instant + Duration::from_secs(10),
            OutputRunState::Paused,
            Some(12_000),
        );
        state
            .capture_bookmark(" Paused interview ", Now::fixture(12_000))
            .unwrap();
        let note = &state.bookmarks.archive.entries[0];
        assert_eq!(note.name, "Paused interview");
        assert_eq!(note.session_elapsed_ms, 11_000);
        assert_eq!(
            note.recording,
            RecordingTime::Observed {
                duration_ms: 12_000,
                paused: true,
                age_ms: 1_000
            }
        );
        state
            .capture_bookmark("Old sample", Now::fixture(17_000))
            .unwrap();
        assert_eq!(
            state.bookmarks.archive.entries[1].recording,
            RecordingTime::Unavailable
        );
        observe(
            &mut state,
            start.instant + Duration::from_secs(20),
            OutputRunState::Active,
            None,
        );
        observe(
            &mut state,
            start.instant + Duration::from_secs(19),
            OutputRunState::Paused,
            Some(12_000),
        );
        state
            .capture_bookmark("Transport restart", Now::fixture(22_000))
            .unwrap();
        assert_eq!(
            state.bookmarks.archive.entries[2].recording,
            RecordingTime::Unavailable
        );
        observe(
            &mut state,
            start.instant + Duration::from_secs(22),
            OutputRunState::Active,
            Some(500),
        );
        state.workspace.pending = true;
        state
            .capture_bookmark("Changing controls", Now::fixture(24_000))
            .unwrap();
        assert_eq!(
            state.bookmarks.archive.entries[3].recording,
            RecordingTime::Unavailable
        );
        assert_eq!(
            state.bookmarks.archive.entries[0].recording,
            RecordingTime::Observed {
                duration_ms: 12_000,
                paused: true,
                age_ms: 1_000
            }
        );
    }

    #[test]
    fn bookmarks_preserve_context_across_collection_changes_disconnect_and_archive_reload() {
        let start = Now::fixture(1_000);
        let mut state = connected(start);
        state.capture_bookmark("Interview", start).unwrap();
        state.invalidate_collection_runtime(start);
        state.scope.set_collection(Some("Gaming"));
        state.capture_bookmark("Game", Now::fixture(2_000)).unwrap();
        assert_eq!(
            state.bookmarks.archive.entries[0].collection.as_deref(),
            Some("Interview")
        );
        assert_eq!(
            state.bookmarks.archive.entries[1].collection.as_deref(),
            Some("Gaming")
        );
        assert_eq!(
            state.bookmarks.archive.entries[0].session_id,
            state.bookmarks.archive.entries[1].session_id
        );
        let archive = state.bookmarks.archive.clone();
        state.reset_obs_session(ObsStatus::Disconnected, start);
        assert_eq!(
            state.capture_bookmark(
                "Disconnected",
                Now {
                    unix_ms: 2_000,
                    ..start
                }
            ),
            Err(BookmarkError::Unavailable)
        );
        state = connected(start);
        state.load_bookmarks(Ok(archive), start);
        state
            .capture_bookmark(
                "Reconnected",
                Now {
                    unix_ms: 3_000,
                    ..start
                },
            )
            .unwrap();
        assert_ne!(
            state.bookmarks.archive.entries[0].session_id,
            state.bookmarks.archive.entries[2].session_id
        );
        assert_eq!(state.bookmarks.archive.entries[2].id, 3);
        assert!(state.bookmarks.rename(1, "Edited"));
        assert!(!state.bookmarks.rename(1, "bad\nname"));
        assert!(state.bookmarks.remove(2));
        assert!(!state.bookmarks.remove(2));
        state.load_bookmarks(Err("corrupt".into()), start);
        assert!(!state.bookmarks.rename(1, "Must not overwrite"));
        assert_eq!(
            state.capture_bookmark(
                "Blocked",
                Now {
                    unix_ms: 4_000,
                    ..start
                }
            ),
            Err(BookmarkError::Unavailable)
        );
    }

    #[test]
    fn bookmarks_load_retry_keeps_connection_clock_and_capacity_never_evicts_notes() {
        let start = Now::fixture(1_000);
        let mut state = connected(start);
        state.bookmarks.load_error = Some("unreadable".into());
        state.bookmarks.begin_session(start);
        state.load_bookmarks(Ok(BookmarkArchive::default()), start);
        state
            .capture_bookmark("Recovered", Now::fixture(11_000))
            .unwrap();
        assert_eq!(
            state.bookmarks.archive.entries[0].session_elapsed_ms,
            10_000
        );
        assert_eq!(
            state.bookmarks.archive.entries[0].session_started_unix_ms,
            1_000
        );
        let first = state.bookmarks.archive.entries[0].clone();
        state
            .bookmarks
            .archive
            .entries
            .resize(BOOKMARK_LIMIT, first.clone());
        let next = state.bookmarks.archive.next_id;
        assert_eq!(
            state.capture_bookmark("Full", start),
            Err(BookmarkError::Full)
        );
        assert_eq!(state.bookmarks.archive.next_id, next);
        assert_eq!(state.bookmarks.archive.entries[0], first);
        assert_eq!(
            state.capture_bookmark(" ", start),
            Err(BookmarkError::InvalidName)
        );
    }
}

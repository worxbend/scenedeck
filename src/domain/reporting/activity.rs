//! Bounded factual OBS activity.

use crate::domain::kernel::string_enum::string_enum;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

string_enum! {
    /// Where an activity record came from.
    pub(crate) enum ActivityOrigin {
        Requested => "requested",
        Observed => "observed",
        Failed => "failed",
        Connection => "connection",
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ActivityRecord {
    pub(crate) timestamp_unix_ms: u64,
    pub(crate) origin: ActivityOrigin,
    pub(crate) description: String,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ActivityLog {
    pub(crate) entries: VecDeque<ActivityRecord>,
    /// Records pushed so far, which is also the newest record's number. A
    /// count that reports do arithmetic on, not a fence.
    received: u64,
}

impl ActivityLog {
    pub(crate) const LIMIT: usize = 200;
    pub(crate) fn push(&mut self, entry: ActivityRecord) {
        self.received = self.received.saturating_add(1);
        while self.entries.len() >= Self::LIMIT {
            self.entries.pop_front();
        }
        self.entries.push_back(entry);
    }

    /// Monotonic receipt cursor; lets longer-lived reports detect ring-buffer gaps.
    pub(crate) fn received(&self) -> u64 {
        self.received
    }

    pub(crate) fn numbered(&self) -> impl Iterator<Item = (u64, &ActivityRecord)> {
        let first = self.received.saturating_sub(self.entries.len() as u64) + 1;
        self.entries
            .iter()
            .enumerate()
            .map(move |(index, entry)| (first + index as u64, entry))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn activity_evicts_oldest_entry() {
        let mut log = ActivityLog::default();
        for timestamp in 0..205 {
            log.push(ActivityRecord {
                timestamp_unix_ms: timestamp,
                origin: ActivityOrigin::Observed,
                description: String::new(),
            });
        }
        assert_eq!(log.entries.len(), 200);
        assert_eq!(log.entries.front().unwrap().timestamp_unix_ms, 5);
    }
}

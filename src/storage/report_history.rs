//! Bounded session history with optimistic conflict detection and atomic replacement.

use super::error::{ForFile, StorageError, StoreFile, StoreRule};
use crate::domain::reporting::{
    bookmark::BOOKMARK_LIMIT,
    session_report::{SessionReport, EVENT_LIMIT, HISTORY_LIMIT, SAMPLE_LIMIT},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashSet, VecDeque},
    io,
    path::Path,
};

const FILE_LIMIT: usize = 64 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct HistoryArchive {
    version: u32,
    pub entries: VecDeque<SessionReport>,
}

impl Default for HistoryArchive {
    fn default() -> Self {
        Self {
            version: 1,
            entries: VecDeque::new(),
        }
    }
}

fn valid_number(value: Option<f64>) -> bool {
    value.is_none_or(|value| value.is_finite() && value >= 0.0)
}

impl HistoryArchive {
    fn validate(&self) -> Result<(), StorageError> {
        let mut ids = HashSet::new();
        if self.version != 1 || self.entries.len() > HISTORY_LIMIT {
            return Err(StorageError::rejected(
                StoreFile::SessionHistory,
                StoreRule::UnsupportedSessionHistory,
            ));
        }
        for report in &self.entries {
            if report.version() != 1
                || report.id().is_empty()
                || report.id().len() > 256
                || !report
                    .id()
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
                || !ids.insert(report.id())
                || report.events().len() > EVENT_LIMIT
                || report.samples().len() > SAMPLE_LIMIT
                || report.bookmark_ids().len() > BOOKMARK_LIMIT
                || report.bookmark_ids().contains(&0)
                || report.bookmark_ids().iter().collect::<HashSet<_>>().len()
                    != report.bookmark_ids().len()
                || report
                    .omitted_samples()
                    .checked_add(report.samples().len() as u64)
                    != Some(report.samples_seen())
                || !valid_number(report.peak_cpu_percent())
                || !valid_number(report.minimum_fps())
                || report.samples().iter().any(|sample| {
                    [
                        sample.cpu_percent,
                        sample.fps,
                        sample.render_ms,
                        sample.free_disk_mib,
                        sample.bitrate_kbps,
                    ]
                    .into_iter()
                    .any(|value| !valid_number(value))
                })
            {
                return Err(StorageError::rejected(
                    StoreFile::SessionHistory,
                    StoreRule::InvalidSessionReport,
                ));
            }
        }
        Ok(())
    }

    pub fn upsert(&mut self, report: SessionReport) -> Result<(), StorageError> {
        if let Some(existing) = self
            .entries
            .iter_mut()
            .find(|entry| entry.id() == report.id())
        {
            if existing.started_unix_ms() != report.started_unix_ms()
                || existing.connection_id() != report.connection_id()
                || existing.endpoint() != report.endpoint()
            {
                return Err(StorageError::rejected(
                    StoreFile::SessionHistory,
                    StoreRule::SessionIdentityCollision,
                ));
            }
            *existing = report;
        } else {
            self.entries.push_back(report);
        }
        Ok(())
    }

    /// Receipt order is retained even if the wall clock moves backwards.
    pub fn retain(&mut self, count: usize) {
        while self.entries.len() > count.clamp(1, HISTORY_LIMIT) {
            self.entries.pop_front();
        }
    }
}

fn decode(read: io::Result<String>) -> Result<HistoryArchive, StorageError> {
    let text = match read {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(HistoryArchive::default())
        }
        Err(error) => return Err(StorageError::io(StoreFile::SessionHistory, error)),
    };
    let archive: HistoryArchive =
        serde_json::from_str(&text).for_file(StoreFile::SessionHistory)?;
    archive.validate()?;
    Ok(archive)
}

pub(crate) fn read(path: &Path) -> Result<HistoryArchive, StorageError> {
    decode(super::small_file::read_to_string(path, FILE_LIMIT))
}

pub(crate) fn write(
    path: &Path,
    expected: &HistoryArchive,
    replacement: &HistoryArchive,
) -> Result<(), StorageError> {
    replacement.validate()?;
    // Cooperative writers compare the locked read with the archive they
    // observed, and leave the file alone when another writer landed first.
    super::store::transact(
        super::store::Transaction {
            path,
            file: StoreFile::SessionHistory,
            limit: FILE_LIMIT,
        },
        decode,
        |current| {
            if &current != expected {
                return Err(StorageError::conflict(StoreFile::SessionHistory));
            }
            Ok(())
        },
        |_| serde_json::to_vec(replacement).for_file(StoreFile::SessionHistory),
        |bytes| super::store::fits(StoreFile::SessionHistory, FILE_LIMIT, bytes),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::OpenOptions;

    fn report(id: u64) -> SessionReport {
        SessionReport::new(id, 100 - id, "connection".into(), "fixture:4455".into())
    }
    fn path(label: &str) -> std::path::PathBuf {
        std::env::temp_dir()
            .join(format!("scenedeck-history-{label}-{}", std::process::id()))
            .join("history.json")
    }

    #[test]
    fn retention_uses_session_order_and_refuses_identity_collision() {
        let mut archive = HistoryArchive::default();
        for id in 1..=5 {
            archive.upsert(report(id)).unwrap();
            archive.retain(3);
        }
        assert_eq!(
            archive
                .entries
                .iter()
                .map(|entry| entry.session_id())
                .collect::<Vec<_>>(),
            [3, 4, 5]
        );
        let existing = &archive.entries[0];
        let changed = SessionReport::new(
            existing.session_id(),
            existing.started_unix_ms(),
            existing.connection_id().to_owned(),
            "replacement:4455".into(),
        );
        assert!(archive.upsert(changed).is_err());
        assert_eq!(archive.entries[0].endpoint(), "fixture:4455");
    }

    #[test]
    fn writes_preserve_corrupt_newer_and_concurrently_changed_files() {
        let path = path("conflicts");
        let empty = read(&path).unwrap();
        let mut desired = empty.clone();
        desired.upsert(report(1)).unwrap();
        write(&path, &empty, &desired).unwrap();
        assert_eq!(read(&path).unwrap(), desired);
        let mut second = empty.clone();
        second.upsert(report(2)).unwrap();
        assert!(write(&path, &empty, &second).is_err());
        assert_eq!(read(&path).unwrap(), desired);
        for contents in ["{broken", "{\"version\":2,\"entries\":[]}"] {
            std::fs::write(&path, contents).unwrap();
            assert!(read(&path).is_err());
            assert!(write(&path, &desired, &second).is_err());
            assert_eq!(std::fs::read_to_string(&path).unwrap(), contents);
        }
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn bounded_reads_and_lock_conflicts_preserve_the_archive() {
        let path = path("bounds");
        let empty = HistoryArchive::default();
        write(&path, &empty, &empty).unwrap();
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .open(path.with_extension("lock"))
            .unwrap();
        lock.try_lock().unwrap();
        assert!(write(&path, &empty, &empty).is_err());
        drop(lock);
        let file = OpenOptions::new().write(true).open(&path).unwrap();
        file.set_len(FILE_LIMIT as u64 + 1).unwrap();
        assert!(read(&path).is_err());
        assert!(write(&path, &empty, &empty).is_err());
        assert_eq!(
            std::fs::metadata(&path).unwrap().len(),
            FILE_LIMIT as u64 + 1
        );
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn fractional_telemetry_roundtrips_without_false_disk_conflicts() {
        let path = path("fractional");
        let empty = HistoryArchive::default();
        let mut archive = empty.clone();
        let mut report = report(1);
        let mut stats = crate::domain::test_support::health::stats();
        // Without serde_json's exact float parser this loses one bit on read,
        // so the next checkpoint incorrectly sees a concurrent file change.
        stats.cpu_usage_percent = f64::from_bits(0x405c0d86c7a996b8);
        report.sample(crate::domain::reporting::session_report::ReportSample::new(
            10,
            stats,
            Some(123.23456789123456),
            None,
        ));
        archive.upsert(report).unwrap();
        write(&path, &empty, &archive).unwrap();
        assert_eq!(read(&path).unwrap(), archive);
        write(&path, &archive, &archive).unwrap();
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn session_report_fixture_round_trips() {
        let fixture = include_str!("fixtures/session-report.json");
        crate::storage::golden::json_round_trip::<HistoryArchive>(fixture);
        serde_json::from_str::<HistoryArchive>(fixture)
            .unwrap()
            .validate()
            .unwrap();
    }
}

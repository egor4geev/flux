use std::path::Path;
use std::sync::Mutex;

use chrono::NaiveDate;
use rusqlite::Connection;

use crate::api::{FeaturesResponse, OverviewResponse, RetentionResponse};
use crate::model::validation::ValidatedBatch;

use super::super::enums::ingest_outcome::IngestOutcome;
use super::super::enums::storage_error::StorageError;
use super::super::structs::prune_report::PruneReport;
use super::super::structs::telemetry_store::TelemetryStore;
use super::{ingest, maintenance, queries, schema};

impl TelemetryStore {
    /// Opens or creates a file-backed SQLite WAL telemetry database.
    pub fn open(path: &Path) -> Result<Self, StorageError> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let conn = Connection::open(path)?;
        schema::initialize_connection(&conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    /// Opens an in-memory SQLite database initialized with the full schema.
    pub fn open_in_memory() -> Result<Self, StorageError> {
        let conn = Connection::open_in_memory()?;
        schema::initialize_connection(&conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    /// Returns the active SQLite `journal_mode` pragma value (e.g. `"wal"`).
    pub fn journal_mode(&self) -> Result<String, StorageError> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mode: String = conn.query_row("PRAGMA journal_mode;", [], |row| row.get(0))?;
        Ok(mode)
    }

    /// Checks database responsiveness.
    pub fn health_check(&self) -> Result<(), StorageError> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        maintenance::health_check(&conn)
    }

    /// Ingests a validated telemetry batch atomically with `batch_id` deduplication.
    pub fn ingest_batch(
        &self,
        batch: &ValidatedBatch,
        received_at: i64,
    ) -> Result<IngestOutcome, StorageError> {
        let mut conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        ingest::ingest_batch(&mut conn, batch, received_at)
    }

    /// Returns the overview stats payload for the given rolling window ending on `as_of`.
    pub fn overview(&self, days: u32, as_of: NaiveDate) -> Result<OverviewResponse, StorageError> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        queries::query_overview(&conn, days, as_of)
    }

    /// Returns feature and anonymous error stats for the given window ending on `as_of`.
    pub fn features(&self, days: u32, as_of: NaiveDate) -> Result<FeaturesResponse, StorageError> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        queries::query_features(&conn, days, as_of)
    }

    /// Returns weekly cohort D1/D7/D30 retention stats ending on `as_of`.
    pub fn retention(
        &self,
        weeks: u32,
        as_of: NaiveDate,
    ) -> Result<RetentionResponse, StorageError> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        queries::query_retention(&conn, weeks, as_of)
    }

    /// Deletes raw events and dedup markers older than `ttl_days` while keeping daily aggregates.
    pub fn prune_expired(
        &self,
        ttl_days: u32,
        now_unix_secs: i64,
    ) -> Result<PruneReport, StorageError> {
        let mut conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        maintenance::prune_expired(&mut conn, ttl_days, now_unix_secs)
    }

    /// Creates a consistent online backup of the database at `dest_path`.
    pub fn backup_to_path(&self, dest_path: &Path) -> Result<(), StorageError> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        maintenance::backup_to_path(&conn, dest_path)
    }
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;
    use tempfile::tempdir;
    use uuid::Uuid;

    use crate::api::{Arch, EventBatch, EventItem, EventKind, OperatingSystem};
    use crate::model::validation::validate_batch;

    use super::{IngestOutcome, TelemetryStore};

    fn ts(year: i32, month: u32, day: u32, hour: u32) -> i64 {
        NaiveDate::from_ymd_opt(year, month, day)
            .expect("valid test date")
            .and_hms_opt(hour, 0, 0)
            .expect("valid test time")
            .and_utc()
            .timestamp()
    }

    #[test]
    fn enables_wal_mode_on_disk_and_supports_online_backup() {
        let dir = tempdir().expect("tempdir");
        let db_path = dir.path().join("telemetry.db");
        let backup_path = dir.path().join("backups").join("snapshot.db");

        let store = TelemetryStore::open(&db_path).expect("open store");
        assert_eq!(store.journal_mode().expect("journal_mode"), "wal");

        let now = ts(2026, 12, 28, 12);
        let batch = validate_batch(
            EventBatch {
                batch_id: Uuid::new_v4().to_string(),
                install_id: Uuid::new_v4().to_string(),
                app_version: "0.11.0-beta.4".to_string(),
                os: OperatingSystem::Macos,
                arch: Arch::Aarch64,
                events: vec![EventItem {
                    at: ts(2026, 12, 28, 10),
                    kind: EventKind::BoardShow,
                }],
            },
            now,
        )
        .expect("valid batch");
        assert_eq!(
            store.ingest_batch(&batch, now).expect("ingest"),
            IngestOutcome::Accepted(1)
        );

        store.backup_to_path(&backup_path).expect("backup");
        let restored = TelemetryStore::open(&backup_path).expect("open backup");
        let features = restored
            .features(7, NaiveDate::from_ymd_opt(2026, 12, 28).expect("date"))
            .expect("features");
        assert_eq!(features.totals.boards.board_show, 1);
    }

    #[test]
    fn deduplicates_batches_and_aggregates_overview_and_features() {
        let store = TelemetryStore::open_in_memory().expect("in-memory store");
        let as_of = NaiveDate::from_ymd_opt(2026, 12, 28).expect("date");
        let now = ts(2026, 12, 28, 18);

        let b1 = make_batch(
            &Uuid::new_v4().to_string(),
            "0.11.0-beta.4",
            OperatingSystem::Macos,
            Arch::Aarch64,
            vec![
                EventItem {
                    at: ts(2026, 12, 21, 10),
                    kind: EventKind::TimeEditor,
                },
                EventItem {
                    at: ts(2026, 12, 21, 10) + 60,
                    kind: EventKind::AgentClaude,
                },
                EventItem {
                    at: ts(2026, 12, 22, 11),
                    kind: EventKind::TimeBoard,
                },
                EventItem {
                    at: ts(2026, 12, 28, 9),
                    kind: EventKind::CliError,
                },
            ],
            now,
        );
        assert_eq!(
            store.ingest_batch(&b1, now).expect("first"),
            IngestOutcome::Accepted(4)
        );
        assert_eq!(
            store.ingest_batch(&b1, now + 5).expect("dup"),
            IngestOutcome::Duplicate
        );

        let b2 = make_batch(
            &Uuid::new_v4().to_string(),
            "0.11.0",
            OperatingSystem::Linux,
            Arch::X86_64,
            vec![
                EventItem {
                    at: ts(2026, 12, 21, 14),
                    kind: EventKind::FlowSuccess,
                },
                EventItem {
                    at: ts(2026, 12, 21, 15),
                    kind: EventKind::TimeChat,
                },
            ],
            now,
        );
        assert_eq!(
            store.ingest_batch(&b2, now).expect("b2"),
            IngestOutcome::Accepted(2)
        );

        let overview = store.overview(14, as_of).expect("overview");
        assert_eq!(overview.summary.dau, 1);
        assert_eq!(overview.summary.wau, 1);
        assert_eq!(overview.summary.mau, 2);
        assert_eq!(overview.summary.window_active_installs, 2);
        assert_eq!(overview.summary.total_installs, 2);
        assert_eq!(overview.summary.total_active_minutes, 3);
        assert_eq!(overview.time_buckets_minutes.time_editor, 1);
        assert_eq!(overview.time_buckets_minutes.time_board, 1);
        assert_eq!(overview.time_buckets_minutes.time_chat, 1);

        let features = store.features(14, as_of).expect("features");
        assert_eq!(features.totals.agents.agent_claude, 1);
        assert_eq!(features.totals.flows.flow_success, 1);
        assert_eq!(features.totals.errors.cli_error, 1);
    }

    #[test]
    fn computes_weekly_d1_d7_d30_cohort_retention() {
        let store = TelemetryStore::open_in_memory().expect("in-memory store");
        let as_of = NaiveDate::from_ymd_opt(2026, 12, 28).expect("date");
        let now = ts(2026, 12, 28, 18);

        let w52_retained = make_batch(
            &Uuid::new_v4().to_string(),
            "0.11.0-beta.4",
            OperatingSystem::Macos,
            Arch::Aarch64,
            vec![
                EventItem {
                    at: ts(2026, 12, 21, 10),
                    kind: EventKind::TimeEditor,
                },
                EventItem {
                    at: ts(2026, 12, 22, 11),
                    kind: EventKind::TimeBoard,
                },
                EventItem {
                    at: ts(2026, 12, 28, 9),
                    kind: EventKind::BoardShow,
                },
            ],
            now,
        );
        let w52_churned = make_batch(
            &Uuid::new_v4().to_string(),
            "0.11.0",
            OperatingSystem::Linux,
            Arch::X86_64,
            vec![EventItem {
                at: ts(2026, 12, 21, 14),
                kind: EventKind::TimeChat,
            }],
            now,
        );
        let w48_d30 = make_batch(
            &Uuid::new_v4().to_string(),
            "0.11.0-beta.2.1",
            OperatingSystem::Windows,
            Arch::X86_64,
            vec![
                EventItem {
                    at: ts(2026, 11, 28, 12),
                    kind: EventKind::BoardShow,
                },
                EventItem {
                    at: ts(2026, 12, 28, 12),
                    kind: EventKind::BoardSave,
                },
            ],
            now,
        );

        store.ingest_batch(&w52_retained, now).expect("w52 a");
        store.ingest_batch(&w52_churned, now).expect("w52 b");
        store.ingest_batch(&w48_d30, now).expect("w48");

        let retention = store.retention(8, as_of).expect("retention");
        let w52 = retention
            .cohorts
            .iter()
            .find(|c| c.week_start == "2026-12-21")
            .expect("2026-12-21 cohort");
        assert_eq!(
            (
                w52.cohort_size,
                w52.d1_retained,
                w52.d7_retained,
                w52.d30_retained
            ),
            (2, 1, 1, 0)
        );
        assert_eq!((w52.d1_rate, w52.d7_rate), (0.5, 0.5));

        let w48 = retention
            .cohorts
            .iter()
            .find(|c| c.week_start == "2026-11-23")
            .expect("2026-11-23 cohort");
        assert_eq!((w48.cohort_size, w48.d30_retained), (1, 1));
        assert_eq!(w48.d30_rate, 1.0);
    }

    fn make_batch(
        install_id: &str,
        app_version: &str,
        os: OperatingSystem,
        arch: Arch,
        events: Vec<EventItem>,
        now: i64,
    ) -> crate::model::validation::ValidatedBatch {
        validate_batch(
            EventBatch {
                batch_id: Uuid::new_v4().to_string(),
                install_id: install_id.to_string(),
                app_version: app_version.to_string(),
                os,
                arch,
                events,
            },
            now,
        )
        .expect("valid batch")
    }

    #[test]
    fn prunes_expired_raw_events_while_preserving_daily_aggregates() {
        let store = TelemetryStore::open_in_memory().expect("store");
        let now = ts(2026, 12, 28, 12);
        let old_ts = ts(2026, 9, 1, 12); // > 90 days before 2026-12-28

        let old_batch = validate_batch(
            EventBatch {
                batch_id: Uuid::new_v4().to_string(),
                install_id: Uuid::new_v4().to_string(),
                app_version: "0.11.0-beta.4".to_string(),
                os: OperatingSystem::Windows,
                arch: Arch::X86_64,
                events: vec![EventItem {
                    at: old_ts,
                    kind: EventKind::BoardSave,
                }],
            },
            now,
        )
        .expect("old batch");
        store.ingest_batch(&old_batch, old_ts).expect("ingest old");

        let report = store.prune_expired(90, now).expect("prune");
        assert_eq!(report.raw_events_deleted, 1);
        assert_eq!(report.received_batches_deleted, 1);

        // Daily aggregate must remain intact indefinitely after raw TTL purge.
        let features = store
            .features(7, NaiveDate::from_ymd_opt(2026, 9, 5).expect("date"))
            .expect("features");
        assert_eq!(features.totals.boards.board_save, 1);
    }
}

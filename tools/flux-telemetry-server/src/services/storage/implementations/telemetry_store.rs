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

    pub fn stats(
        &self,
        report: &str,
        q: crate::api::StatsQuery,
        as_of: NaiveDate,
    ) -> Result<serde_json::Value, StorageError> {
        use super::reports;
        use serde_json::to_value;
        let days = q.days.unwrap_or(30).clamp(1, 365);
        let channel = q.channel.as_deref().unwrap_or("stable");
        let hide = !matches!(q.exclude_internal.as_deref(), Some("0" | "false"));
        let start = as_of - chrono::Duration::days(i64::from(days) - 1);
        let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let tx = conn.transaction()?;
        tx.execute(
            "UPDATE selection SET channel=?,hide=?,start=?,finish=?",
            rusqlite::params![channel, hide, start.to_string(), as_of.to_string()],
        )?;
        let mut body = match report {
            "overview" => to_value(queries::query_overview(&tx, days, as_of)?)?,
            "features" => to_value(queries::query_features(&tx, days, as_of)?)?,
            "retention" => to_value(queries::query_retention(
                &tx,
                q.weeks.unwrap_or(8).clamp(1, 52),
                as_of,
            )?)?,
            "system" => reports::system(&tx)?,
            "installs" => reports::installs(&tx, q.limit.unwrap_or(100).clamp(1, 500))?,
            "funnel" => reports::funnel(&tx)?,
            _ => return Err(rusqlite::Error::InvalidQuery.into()),
        };
        if report != "retention" {
            body["days"] = days.into()
        }
        body["channel"] = channel.into();
        body["exclude_internal"] = hide.into();
        tx.commit()?;
        Ok(body)
    }

    pub fn features(&self, days: u32, as_of: NaiveDate) -> Result<FeaturesResponse, StorageError> {
        Ok(serde_json::from_value(self.stats(
            "features",
            crate::api::StatsQuery {
                days: Some(days),
                ..Default::default()
            },
            as_of,
        )?)?)
    }

    pub fn overview(&self, days: u32, as_of: NaiveDate) -> Result<OverviewResponse, StorageError> {
        Ok(serde_json::from_value(self.stats(
            "overview",
            crate::api::StatsQuery {
                days: Some(days),
                ..Default::default()
            },
            as_of,
        )?)?)
    }

    pub fn retention(
        &self,
        weeks: u32,
        as_of: NaiveDate,
    ) -> Result<RetentionResponse, StorageError> {
        Ok(serde_json::from_value(self.stats(
            "retention",
            crate::api::StatsQuery {
                weeks: Some(weeks),
                ..Default::default()
            },
            as_of,
        )?)?)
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

    use crate::api::{
        Arch, Channel, EventBatch, EventItem, EventKind, OperatingSystem, StatsQuery,
    };
    use crate::model::validation::validate_batch;

    use super::{IngestOutcome, TelemetryStore};

    fn event(at: i64, kind: EventKind) -> EventItem {
        EventItem {
            at,
            kind,
            value: None,
            reason: None,
            adapter: None,
            provider: None,
        }
    }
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
                channel: None,
                schema_version: None,
                system_profile: None,
                environment: None,
                batch_id: Uuid::new_v4().to_string(),
                install_id: Uuid::new_v4().to_string(),
                app_version: "0.11.0-beta.4".to_string(),
                os: OperatingSystem::Macos,
                arch: Arch::Aarch64,
                events: vec![event(ts(2026, 12, 28, 10), EventKind::BoardShow)],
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
        assert_eq!(features.totals.boards.show, 1);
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
                event(ts(2026, 12, 21, 10), EventKind::TimeEditor),
                event(ts(2026, 12, 21, 10) + 60, EventKind::AgentClaude),
                event(ts(2026, 12, 22, 11), EventKind::TimeBoard),
                event(ts(2026, 12, 28, 9), EventKind::CliError),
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
                event(ts(2026, 12, 21, 14), EventKind::FlowSuccess),
                event(ts(2026, 12, 21, 15), EventKind::TimeChat),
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
        assert_eq!(overview.summary.engaged_installs, 1);
        assert_eq!(overview.summary.total_installs, 2);
        assert_eq!(overview.summary.active_minutes, 3);
        assert_eq!(overview.time_buckets.editor, 1);
        assert_eq!(overview.time_buckets.board, 1);
        assert_eq!(overview.time_buckets.chat, 1);

        let features = store.features(14, as_of).expect("features");
        assert_eq!(features.totals.agents.claude, 1);
        assert_eq!(features.totals.flows.success, 1);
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
                event(ts(2026, 12, 21, 10), EventKind::TimeEditor),
                event(ts(2026, 12, 22, 11), EventKind::TimeBoard),
                event(ts(2026, 12, 28, 9), EventKind::BoardShow),
            ],
            now,
        );
        let w52_churned = make_batch(
            &Uuid::new_v4().to_string(),
            "0.11.0",
            OperatingSystem::Linux,
            Arch::X86_64,
            vec![event(ts(2026, 12, 21, 14), EventKind::TimeChat)],
            now,
        );
        let w48_d30 = make_batch(
            &Uuid::new_v4().to_string(),
            "0.11.0-beta.2.1",
            OperatingSystem::Windows,
            Arch::X86_64,
            vec![
                event(ts(2026, 11, 28, 12), EventKind::BoardShow),
                event(ts(2026, 12, 28, 12), EventKind::BoardSave),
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
            .find(|c| c.cohort_start_day == "2026-12-21")
            .expect("2026-12-21 cohort");
        assert_eq!(
            (
                w52.installs,
                w52.d1_retained,
                w52.d7_retained,
                w52.d30_retained
            ),
            (2, 1, 1, 0)
        );
        assert_eq!((w52.d1_rate, w52.d7_rate), (Some(0.5), Some(0.5)));

        let w48 = retention
            .cohorts
            .iter()
            .find(|c| c.cohort_start_day == "2026-11-23")
            .expect("2026-11-23 cohort");
        assert_eq!((w48.installs, w48.d30_retained), (1, 1));
        assert_eq!(w48.d30_rate, Some(1.0));
    }

    #[test]
    fn retention_only_counts_mature_installs() -> Result<(), Box<dyn std::error::Error>> {
        let store = TelemetryStore::open_in_memory()?;
        let today = NaiveDate::from_ymd_opt(2026, 12, 23).ok_or("date")?;
        let now = ts(2026, 12, 23, 12);
        // Same cohort. The second return is tomorrow, outside this snapshot.
        for first in [now - 86400, now] {
            let b = make_batch(
                &Uuid::new_v4().to_string(),
                "0.11.0",
                OperatingSystem::Macos,
                Arch::Aarch64,
                vec![
                    event(first, EventKind::TimeChat),
                    event(first + 86400, EventKind::TimeChat),
                ],
                now + 86400,
            );
            store.ingest_batch(&b, now + 86400)?;
        }
        let report = serde_json::to_value(store.retention(1, today)?)?;
        let c = &report["cohorts"][0];
        assert_eq!(c["installs"], 2);
        assert_eq!(c["d1_retained"], 1);
        assert_eq!(c["d1_rate"], 1.0);
        assert!(c["d7_rate"].is_null() && c["d30_rate"].is_null());
        let later = store.retention(2, today + chrono::Duration::days(7))?;
        assert_eq!(later.cohorts[0].d7_rate, Some(0.0));
        Ok(())
    }

    #[test]
    fn upgraded_installs_are_not_new_launches() -> Result<(), Box<dyn std::error::Error>> {
        let store = TelemetryStore::open_in_memory()?;
        let now = ts(2026, 12, 30, 12);
        let launch = event(now, EventKind::AppFirstLaunch);
        // Beta 1 sent the first launch of everyone who upgraded. The third install used the
        // stable channel before, so its beta profile alone looks new.
        let honest = vec![launch, event(now + 60, EventKind::TimeChat)];
        for (old, channel, new) in [
            (None, Channel::Stable, honest),
            (Some(Channel::Stable), Channel::Stable, vec![launch]),
            (Some(Channel::Stable), Channel::Beta, vec![launch]),
        ] {
            let id = Uuid::new_v4().to_string();
            let send = |channel, at, events| {
                let (os, arch) = (OperatingSystem::Macos, Arch::Aarch64);
                let mut b = make_batch(&id, "0.12.0-beta.1", os, arch, events, at);
                b.channel = channel;
                store.ingest_batch(&b, at)
            };
            if let Some(channel) = old {
                let at = ts(2026, 10, 1, 12);
                send(channel, at, vec![event(at, EventKind::TimeEditor)])?;
            }
            send(channel, now + 60, new)?;
        }
        let day = NaiveDate::from_ymd_opt(2026, 12, 31).ok_or("date")?;
        for (channel, expected) in [("all", 1), ("stable", 1), ("beta", 0)] {
            let query = StatsQuery {
                days: Some(31),
                channel: Some(channel.into()),
                ..Default::default()
            };
            let report = store.stats("funnel", query, day)?;
            assert_eq!(report["total_installs"], expected, "{channel}");
            assert_eq!(report["steps"][0]["count"], expected, "{channel}");
        }
        Ok(())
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
                channel: None,
                schema_version: None,
                system_profile: None,
                environment: None,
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
                channel: None,
                schema_version: None,
                system_profile: None,
                environment: None,
                batch_id: Uuid::new_v4().to_string(),
                install_id: Uuid::new_v4().to_string(),
                app_version: "0.11.0-beta.4".to_string(),
                os: OperatingSystem::Windows,
                arch: Arch::X86_64,
                events: vec![event(old_ts, EventKind::BoardSave)],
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
        assert_eq!(features.totals.boards.save, 1);
    }
}

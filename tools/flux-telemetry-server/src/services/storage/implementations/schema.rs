use rusqlite::Connection;

use super::super::enums::storage_error::StorageError;

const SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS received_batches (
    batch_id TEXT PRIMARY KEY NOT NULL,
    received_at INTEGER NOT NULL
) WITHOUT ROWID;

CREATE INDEX IF NOT EXISTS idx_received_batches_received_at
    ON received_batches (received_at);

CREATE TABLE IF NOT EXISTS raw_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    batch_id TEXT NOT NULL,
    install_id TEXT NOT NULL,
    event_at INTEGER NOT NULL,
    day TEXT NOT NULL,
    kind TEXT NOT NULL,
    app_version TEXT NOT NULL,
    os TEXT NOT NULL,
    arch TEXT NOT NULL,
    payload TEXT NOT NULL,
    received_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_raw_events_event_at
    ON raw_events (event_at);

CREATE INDEX IF NOT EXISTS idx_raw_events_received_at
    ON raw_events (received_at);

CREATE TABLE IF NOT EXISTS installs (
    install_id TEXT PRIMARY KEY NOT NULL,
    first_seen_day TEXT NOT NULL,
    last_seen_day TEXT NOT NULL,
    last_app_version TEXT NOT NULL,
    os TEXT NOT NULL,
    arch TEXT NOT NULL
) WITHOUT ROWID;

CREATE INDEX IF NOT EXISTS idx_installs_first_seen_day
    ON installs (first_seen_day);

CREATE TABLE IF NOT EXISTS daily_active (
    day TEXT NOT NULL,
    install_id TEXT NOT NULL,
    app_version TEXT NOT NULL,
    os TEXT NOT NULL,
    arch TEXT NOT NULL,
    PRIMARY KEY (day, install_id)
) WITHOUT ROWID;

CREATE INDEX IF NOT EXISTS idx_daily_active_install_day
    ON daily_active (install_id, day);

CREATE TABLE IF NOT EXISTS daily_time_buckets (
    day TEXT NOT NULL,
    bucket TEXT NOT NULL,
    minutes INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (day, bucket)
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS daily_features (
    day TEXT NOT NULL,
    feature TEXT NOT NULL,
    events_count INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (day, feature)
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS daily_errors (
    day TEXT NOT NULL,
    error_kind TEXT NOT NULL,
    events_count INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (day, error_kind)
) WITHOUT ROWID;
"#;

/// Configures WAL mode pragmas and applies idempotent DDL migrations.
pub(in crate::services::storage) fn initialize_connection(
    conn: &Connection,
) -> Result<(), StorageError> {
    conn.execute_batch(
        "PRAGMA auto_vacuum = INCREMENTAL;\n\
         PRAGMA journal_mode = WAL;\n\
         PRAGMA synchronous = NORMAL;\n\
         PRAGMA foreign_keys = ON;\n\
         PRAGMA busy_timeout = 5000;\n\
         PRAGMA temp_store = MEMORY;",
    )?;
    let tx = rusqlite::Transaction::new_unchecked(conn, rusqlite::TransactionBehavior::Immediate)?;
    tx.execute_batch(SCHEMA_SQL)?;
    if tx.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))? < 2 {
        tx.execute_batch(include_str!("migration.sql"))?;
    }
    tx.commit()?;
    conn.execute_batch(include_str!("slice.sql"))?;
    if let Ok(ids) = std::env::var("FLUX_TELEMETRY_EXCLUDED_INSTALLS") {
        for id in ids.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            let Ok(pattern) = super::exclusions::normalize(id) else {
                eprintln!("warning: skipping invalid ID in FLUX_TELEMETRY_EXCLUDED_INSTALLS");
                continue;
            };
            conn.execute("INSERT OR IGNORE INTO env_exclusions VALUES (?)", [pattern])?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::storage::TelemetryStore;
    use chrono::Utc;

    #[test]
    fn v1_disk_migrates_once_with_live_and_expired_counts() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v1.db");
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(SCHEMA_SQL).unwrap();
        conn.execute_batch("
 PRAGMA user_version=1;
 INSERT INTO received_batches VALUES('a',unixepoch());
 INSERT INTO installs VALUES ('12345678-0000-4000-8000-000000000001',date('now'),date('now'),'0.11.0','macos','aarch64');
 INSERT INTO daily_active SELECT last_seen_day,install_id,last_app_version,os,arch FROM installs;
 INSERT INTO raw_events SELECT NULL,'a',install_id,unixepoch(),day,'time_editor',app_version,os,arch,'{}',unixepoch() FROM daily_active;
 INSERT INTO daily_time_buckets VALUES(date('now'),'time_editor',3);
 INSERT INTO daily_features VALUES(date('now'),'board_show',7);
 INSERT INTO daily_errors VALUES(date('now'),'crash',2);").unwrap();
        drop(conn);
        for _ in 0..2 {
            let store = TelemetryStore::open(&path).unwrap();
            let today = Utc::now().date_naive();
            let o = store.overview(1, today).unwrap();
            assert_eq!(o.summary.total_installs, 1);
            assert_eq!(o.summary.engaged_installs, 1);
            assert_eq!(o.summary.active_minutes, 3);
            let f = store.features(1, today).unwrap();
            assert_eq!(f.totals.boards.show, 7);
            assert_eq!(f.totals.errors.crash, 2);
            let db = store.conn.lock().unwrap();
            for table in ["received_batches", "raw_events", "installs", "daily_active"] {
                assert_eq!(
                    db.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r
                        .get::<_, usize>(0))
                        .unwrap(),
                    1
                );
            }
        }
    }
}

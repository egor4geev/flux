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
    conn.execute_batch(SCHEMA_SQL)?;
    Ok(())
}

use std::path::Path;
use std::time::Duration;

use rusqlite::backup::Backup;
use rusqlite::{params, Connection, TransactionBehavior};

use super::super::enums::storage_error::StorageError;
use super::super::structs::prune_report::PruneReport;

const SECS_PER_DAY: i64 = 86_400;

/// Deletes expired raw events and deduplication markers older than `ttl_days`.
///
/// Daily aggregate tables and installation cohort records are preserved indefinitely.
pub(in crate::services::storage) fn prune_expired(
    conn: &mut Connection,
    ttl_days: u32,
    now_unix_secs: i64,
) -> Result<PruneReport, StorageError> {
    let cutoff = now_unix_secs.saturating_sub(i64::from(ttl_days) * SECS_PER_DAY);
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let raw_events_deleted = tx.execute(
        "DELETE FROM raw_events WHERE event_at < ?1",
        params![cutoff],
    )?;
    let received_batches_deleted = tx.execute(
        "DELETE FROM received_batches WHERE received_at < ?1",
        params![cutoff],
    )?;
    tx.commit()?;

    if raw_events_deleted > 0 || received_batches_deleted > 0 {
        let _ =
            conn.execute_batch("PRAGMA incremental_vacuum(200);\nPRAGMA wal_checkpoint(PASSIVE);");
    }

    Ok(PruneReport {
        raw_events_deleted,
        received_batches_deleted,
    })
}

/// Performs an online SQLite backup safe to run while WAL writes are active.
pub(in crate::services::storage) fn backup_to_path(
    conn: &Connection,
    dest_path: &Path,
) -> Result<(), StorageError> {
    if let Some(parent) = dest_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let mut dest = Connection::open(dest_path)?;
    let backup = Backup::new(conn, &mut dest)?;
    backup.run_to_completion(100, Duration::from_millis(10), None)?;
    Ok(())
}

/// Verifies that the SQLite connection can answer a lightweight query.
pub(in crate::services::storage) fn health_check(conn: &Connection) -> Result<(), StorageError> {
    let _: i64 = conn.query_row("SELECT 1", [], |row| row.get(0))?;
    Ok(())
}

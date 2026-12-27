use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{params, Connection, TransactionBehavior};

use crate::api::EventItem;
use crate::model::validation::{
    arch_as_str, event_category, event_kind_as_str, os_as_str, EventCategory, ValidatedBatch,
};

use super::super::enums::ingest_outcome::IngestOutcome;
use super::super::enums::storage_error::StorageError;

/// Writes a validated batch and updates all daily aggregates atomically in one transaction.
pub(in crate::services::storage) fn ingest_batch(
    conn: &mut Connection,
    batch: &ValidatedBatch,
    received_at: i64,
) -> Result<IngestOutcome, StorageError> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;

    let inserted = tx.execute(
        "INSERT OR IGNORE INTO received_batches (batch_id, received_at) VALUES (?1, ?2)",
        params![&batch.batch_id, received_at],
    )?;
    if inserted == 0 {
        tx.commit()?;
        return Ok(IngestOutcome::Duplicate);
    }

    let os_str = os_as_str(batch.os);
    let arch_str = arch_as_str(batch.arch);

    let mut active_days: BTreeSet<&str> = BTreeSet::new();
    let mut time_counts: BTreeMap<(&str, &str), i64> = BTreeMap::new();
    let mut feature_counts: BTreeMap<(&str, &str), i64> = BTreeMap::new();
    let mut error_counts: BTreeMap<(&str, &str), i64> = BTreeMap::new();

    {
        let mut insert_raw = tx.prepare_cached(
            "INSERT INTO raw_events \
             (batch_id, install_id, event_at, day, kind, app_version, os, arch, payload, received_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, json(?9), ?10)",
        )?;

        for event in &batch.events {
            let kind_str = event_kind_as_str(event.kind);
            let payload_json = serde_json::to_string(&EventItem {
                at: event.at,
                kind: event.kind,
            })?;
            insert_raw.execute(params![
                &batch.batch_id,
                &batch.install_id,
                event.at,
                &event.day,
                kind_str,
                &batch.app_version,
                os_str,
                arch_str,
                &payload_json,
                received_at,
            ])?;

            active_days.insert(event.day.as_str());
            match event_category(event.kind) {
                EventCategory::TimeBucket => {
                    *time_counts
                        .entry((event.day.as_str(), kind_str))
                        .or_insert(0) += 1;
                }
                EventCategory::Feature => {
                    *feature_counts
                        .entry((event.day.as_str(), kind_str))
                        .or_insert(0) += 1;
                }
                EventCategory::Error => {
                    *error_counts
                        .entry((event.day.as_str(), kind_str))
                        .or_insert(0) += 1;
                }
            }
        }
    }

    if let (Some(first_day), Some(last_day)) = (active_days.first(), active_days.last()) {
        upsert_install(&tx, batch, first_day, last_day, os_str, arch_str)?;
    }
    upsert_daily_active(&tx, batch, &active_days, os_str, arch_str)?;
    upsert_time_buckets(&tx, &time_counts)?;
    upsert_features(&tx, &feature_counts)?;
    upsert_errors(&tx, &error_counts)?;

    tx.commit()?;
    Ok(IngestOutcome::Accepted(batch.events.len()))
}

fn upsert_install(
    tx: &rusqlite::Transaction<'_>,
    batch: &ValidatedBatch,
    first_day: &str,
    last_day: &str,
    os_str: &str,
    arch_str: &str,
) -> Result<(), StorageError> {
    tx.execute(
        "INSERT INTO installs \
         (install_id, first_seen_day, last_seen_day, last_app_version, os, arch) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
         ON CONFLICT(install_id) DO UPDATE SET \
             first_seen_day = MIN(installs.first_seen_day, excluded.first_seen_day), \
             last_seen_day = MAX(installs.last_seen_day, excluded.last_seen_day), \
             last_app_version = CASE \
                 WHEN excluded.last_seen_day >= installs.last_seen_day \
                 THEN excluded.last_app_version ELSE installs.last_app_version END, \
             os = CASE \
                 WHEN excluded.last_seen_day >= installs.last_seen_day \
                 THEN excluded.os ELSE installs.os END, \
             arch = CASE \
                 WHEN excluded.last_seen_day >= installs.last_seen_day \
                 THEN excluded.arch ELSE installs.arch END",
        params![
            &batch.install_id,
            first_day,
            last_day,
            &batch.app_version,
            os_str,
            arch_str
        ],
    )?;
    Ok(())
}

fn upsert_daily_active(
    tx: &rusqlite::Transaction<'_>,
    batch: &ValidatedBatch,
    active_days: &BTreeSet<&str>,
    os_str: &str,
    arch_str: &str,
) -> Result<(), StorageError> {
    let mut stmt = tx.prepare_cached(
        "INSERT INTO daily_active (day, install_id, app_version, os, arch) \
         VALUES (?1, ?2, ?3, ?4, ?5) \
         ON CONFLICT(day, install_id) DO UPDATE SET \
             app_version = excluded.app_version, \
             os = excluded.os, \
             arch = excluded.arch",
    )?;
    for day in active_days {
        stmt.execute(params![
            day,
            &batch.install_id,
            &batch.app_version,
            os_str,
            arch_str
        ])?;
    }
    Ok(())
}

fn upsert_time_buckets(
    tx: &rusqlite::Transaction<'_>,
    counts: &BTreeMap<(&str, &str), i64>,
) -> Result<(), StorageError> {
    let mut stmt = tx.prepare_cached(
        "INSERT INTO daily_time_buckets (day, bucket, minutes) VALUES (?1, ?2, ?3) \
         ON CONFLICT(day, bucket) DO UPDATE SET minutes = minutes + excluded.minutes",
    )?;
    for ((day, bucket), minutes) in counts {
        stmt.execute(params![day, bucket, minutes])?;
    }
    Ok(())
}

fn upsert_features(
    tx: &rusqlite::Transaction<'_>,
    counts: &BTreeMap<(&str, &str), i64>,
) -> Result<(), StorageError> {
    let mut stmt = tx.prepare_cached(
        "INSERT INTO daily_features (day, feature, events_count) VALUES (?1, ?2, ?3) \
         ON CONFLICT(day, feature) DO UPDATE SET events_count = events_count + excluded.events_count",
    )?;
    for ((day, feature), count) in counts {
        stmt.execute(params![day, feature, count])?;
    }
    Ok(())
}

fn upsert_errors(
    tx: &rusqlite::Transaction<'_>,
    counts: &BTreeMap<(&str, &str), i64>,
) -> Result<(), StorageError> {
    let mut stmt = tx.prepare_cached(
        "INSERT INTO daily_errors (day, error_kind, events_count) VALUES (?1, ?2, ?3) \
         ON CONFLICT(day, error_kind) DO UPDATE SET events_count = events_count + excluded.events_count",
    )?;
    for ((day, error_kind), count) in counts {
        stmt.execute(params![day, error_kind, count])?;
    }
    Ok(())
}

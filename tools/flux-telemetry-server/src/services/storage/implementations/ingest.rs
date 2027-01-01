use crate::api::Channel;
use crate::model::validation::{arch_as_str, event_kind_as_str, os_as_str, ValidatedBatch};
use crate::services::storage::{IngestOutcome, StorageError};
use rusqlite::{params, Connection, TransactionBehavior};

pub(super) fn ingest_batch(
    conn: &mut Connection,
    b: &ValidatedBatch,
    received_at: i64,
) -> Result<IngestOutcome, StorageError> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if tx.execute(
        "INSERT OR IGNORE INTO received_batches VALUES (?,?)",
        params![b.batch_id, received_at],
    )? == 0
    {
        return Ok(IngestOutcome::Duplicate);
    }
    let channel = match b.channel {
        Channel::Stable => "stable",
        Channel::Beta => "beta",
    };
    let mut minutes = 0;
    let mut engaged = false;
    {
        let mut raw = tx.prepare_cached(
            "INSERT INTO raw_events (batch_id,install_id,event_at,day,kind,
 app_version,os,arch,payload,received_at,channel)
 VALUES (?,?,?,?,?,?,?,?,?,?,?)",
        )?;
        let mut daily=tx.prepare_cached("INSERT INTO daily_active VALUES (?,?,?,?,?,?,?)
 ON CONFLICT DO UPDATE SET app_version=excluded.app_version,os=excluded.os,arch=excluded.arch,last_at=excluded.last_at
 WHERE excluded.last_at>=last_at")?;
        let mut metric = tx.prepare_cached(
            "INSERT INTO daily_metrics VALUES (?,?,?,?,json_remove(?,'$.at','$.kind'),1)
 ON CONFLICT DO UPDATE SET n=n+1",
        )?;
        for e in &b.events {
            let k = event_kind_as_str(e.item.kind);
            let payload = serde_json::to_string(&e.item)?;
            let os = os_as_str(b.os);
            let arch = arch_as_str(b.arch);
            raw.execute(params![
                b.batch_id,
                b.install_id,
                e.item.at,
                e.day,
                k,
                b.app_version,
                os,
                arch,
                payload,
                received_at,
                channel
            ])?;
            daily.execute(params![
                e.day,
                b.install_id,
                channel,
                b.app_version,
                os,
                arch,
                e.item.at
            ])?;
            metric.execute(params![e.day, b.install_id, channel, k, payload])?;
            if k.starts_with("time_") {
                minutes += 1
            }
            engaged |= matches!(
                k,
                "first_project_opened"
                    | "first_agent_turn_completed"
                    | "agent_claude"
                    | "agent_gemini"
                    | "agent_chatgpt"
                    | "agent_other"
            );
            if super::reports::STEPS.contains(&k) {
                tx.execute(
                    "INSERT INTO install_milestones VALUES (?,?,?,?)
 ON CONFLICT DO UPDATE SET day=min(day,excluded.day)",
                    params![b.install_id, channel, k, e.day],
                )?;
            }
        }
    }
    update_install(&tx, b, channel, minutes, engaged)?;
    tx.commit()?;
    Ok(IngestOutcome::Accepted(b.events.len()))
}

fn update_install(
    tx: &Connection,
    b: &ValidatedBatch,
    channel: &str,
    minutes: i64,
    engaged: bool,
) -> Result<(), StorageError> {
    let Some(last) = b.events.iter().max_by_key(|e| e.item.at) else {
        return Ok(());
    };
    let first = b.events.iter().map(|e| &e.day).min();
    let at = last.item.at;
    tx.execute("INSERT INTO installs(install_id,channel,first_seen_day,last_seen_day,
 last_app_version,os,arch,last_at,active_minutes,engaged)
 VALUES (?,?,?,?,?,?,?,?,?,?)
 ON CONFLICT DO UPDATE SET first_seen_day=min(first_seen_day,excluded.first_seen_day),
 last_seen_day=max(last_seen_day,excluded.last_seen_day),
 last_app_version=iif(excluded.last_at>=last_at,excluded.last_app_version,last_app_version),
 os=iif(excluded.last_at>=last_at,excluded.os,os),arch=iif(excluded.last_at>=last_at,excluded.arch,arch),
 last_at=max(last_at,excluded.last_at),active_minutes=active_minutes+excluded.active_minutes,
 engaged=engaged OR excluded.engaged OR active_minutes+excluded.active_minutes>=3",
 params![b.install_id,channel,first,last.day,b.app_version,os_as_str(b.os),arch_as_str(b.arch),at,minutes,engaged||minutes>=3])?;
    if let Some(p) = &b.system_profile {
        tx.execute(
            "UPDATE installs SET system_profile=?1,profile_at=?2
 WHERE install_id=?3 AND channel=?4 AND coalesce(profile_at,0)<=?2",
            params![serde_json::to_string(p)?, at, b.install_id, channel],
        )?;
    }
    let Some(env) = &b.environment else {
        return Ok(());
    };
    let profile = serde_json::to_string(env)?;
    // Bucket labels are ordered by their leading digit (1, 2, 3-4, 5+).
    // Merge the peak even for late packets without rolling back the rest of the profile.
    tx.execute(
        "UPDATE installs SET environment=json_set(environment,'$.concurrent_agents_max',?1->>'concurrent_agents_max')
         WHERE install_id=?2 AND channel=?3 AND environment_at>?4 AND environment->>'concurrent_agents_max' < ?1->>'concurrent_agents_max'",
        params![profile, b.install_id, channel, at],
    )?;
    let updated = tx.execute(
        "UPDATE installs SET environment=json_set(?1,'$.concurrent_agents_max',
           max(coalesce(environment->>'concurrent_agents_max','1'), ?1->>'concurrent_agents_max')),environment_at=?2
         WHERE install_id=?3 AND channel=?4 AND coalesce(environment_at,0)<=?2",
        params![profile, at, b.install_id, channel],
    )?;
    if updated > 0 {
        tx.execute(
            "DELETE FROM install_plugins WHERE install_id=? AND channel=?",
            params![b.install_id, channel],
        )?;
        for id in &env.official_plugins {
            tx.execute(
                "INSERT INTO install_plugins VALUES (?,?,?)",
                params![b.install_id, channel, id],
            )?;
        }
    }
    Ok(())
}

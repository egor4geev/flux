use crate::api::FeatureTotals;
use crate::services::storage::StorageError;
use rusqlite::Connection;
use serde_json::{json, Value};

pub(super) const STEPS: [&str; 10] = [
    "app_first_launch",
    "onboarding_completed",
    "onboarding_skipped",
    "first_project_opened",
    "first_agent_connected",
    "first_agent_turn_completed",
    "first_board_shown",
    "first_diff_reviewed",
    "first_commit_made",
    "first_run_or_debug",
];

fn objects(conn: &Connection, sql: &str) -> Result<Vec<Value>, StorageError> {
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
    rows.map(|row| Ok(serde_json::from_str(&row?)?)).collect()
}

// The projections and predicates here are internal SQL fragments, never request fields.
pub(super) fn buckets(conn: &Connection, predicate: &str) -> Result<Vec<Value>, StorageError> {
    objects(
        conn,
        &format!(
            "SELECT json_object('bucket',dimensions->>'value','count',sum(n)) FROM metrics
 WHERE dimensions->>'value' IS NOT NULL AND {predicate} GROUP BY dimensions->>'value'"
        ),
    )
}

pub(super) fn breakdowns(conn: &Connection, t: &mut FeatureTotals) -> Result<(), StorageError> {
    t.run_test_dap.durations = buckets(
        conn,
        "(kind GLOB 'run_*' OR kind GLOB 'test_*' OR kind GLOB 'debug_*')",
    )?;
    t.run_test_dap.adapters = objects(
        conn,
        "SELECT json_object('adapter',dimensions->>'adapter','count',sum(n))
 FROM metrics WHERE dimensions->>'adapter' IS NOT NULL GROUP BY dimensions->>'adapter'",
    )?;
    t.errors.crash_by_reason=objects(conn,"SELECT json_object('reason',dimensions->>'reason','count',sum(n))
 FROM metrics WHERE kind='crash' AND dimensions->>'reason' IS NOT NULL GROUP BY dimensions->>'reason'")?;
    t.errors.cli_errors_by_provider_reason=objects(conn,"SELECT json_object('provider',dimensions->>'provider',
 'reason',dimensions->>'reason','count',sum(n))
 FROM metrics WHERE kind='cli_error' AND dimensions->>'reason' IS NOT NULL AND dimensions->>'provider' IS NOT NULL
 GROUP BY dimensions->>'provider',dimensions->>'reason'")?;
    Ok(())
}

pub(super) fn installs(conn: &Connection, limit: u32) -> Result<Value, StorageError> {
    let total: i64 = conn.query_row("SELECT count(*) FROM recent", [], |r| r.get(0))?;
    let rows = objects(
        conn,
        &format!(
            "SELECT json_object(
 'short_id',short_id,'channel',channel,'app_version',last_app_version,'os',os,'arch',arch,
 'os_major',system_profile->>'os_major','ram_bucket',system_profile->>'ram_bucket',
 'tz_bucket',system_profile->>'tz_bucket','install_source',system_profile->>'install_source',
 'cli_agents',json((SELECT json_group_array(name) FROM (
 SELECT 'claude' AS name WHERE environment->>'has_claude_cli'
 UNION ALL SELECT 'codex' WHERE environment->>'has_codex_cli'
 UNION ALL SELECT 'agy' WHERE environment->>'has_agy_cli'))),
 'official_plugins',json(coalesce(environment->'official_plugins','[]')),
 'first_seen_day',first_day,'last_seen_day',last_seen_day,'active_minutes',minutes,
 'engaged',json(iif(is_engaged,'true','false')))
 FROM recent ORDER BY last_at DESC,install_id LIMIT {limit}"
        ),
    )?;
    Ok(json!({"total_matching":total,"installs":rows}))
}

pub(super) fn system(conn: &Connection) -> Result<Value, StorageError> {
    let mut report: Value = conn.query_row(
        "SELECT count(system_profile),
            count(*) FILTER(WHERE environment->>'has_claude_cli'),
            count(*) FILTER(WHERE environment->>'has_codex_cli'),
            count(*) FILTER(WHERE environment->>'has_agy_cli'),
            count(*) FILTER(WHERE environment->>'uses_proxy'=1),
            count(*) FILTER(WHERE environment->>'uses_proxy'=0)
         FROM recent",
        [],
        |r| {
            Ok(json!({
                "installs_with_profile":r.get::<_,u64>(0)?,
                "cli_agents":{
                    "claude":r.get::<_,u64>(1)?,
                    "codex":r.get::<_,u64>(2)?,
                    "agy":r.get::<_,u64>(3)?
                },
                "uses_proxy":{"yes":r.get::<_,u64>(4)?,"no":r.get::<_,u64>(5)?}
            }))
        },
    )?;
    report["os_majors"] = json!(objects(
        conn,
        "SELECT json_object('os',os,'os_major',system_profile->>'os_major','count',count(*))
 FROM recent WHERE system_profile IS NOT NULL GROUP BY os,system_profile->>'os_major'"
    )?);
    report["official_plugins"]=json!(objects(conn,"SELECT json_object('plugin_id',plugin_id,'installs',count(*))
 FROM recent JOIN install_plugins USING(install_id,channel) GROUP BY plugin_id ORDER BY count(*) DESC,plugin_id")?);
    for (column, keys) in [
        (
            "system_profile",
            &[
                "ram_bucket",
                "cpu_cores_bucket",
                "display_scale",
                "monitors_bucket",
                "ui_locale",
                "ui_scale_bucket",
                "theme_mode",
                "tz_bucket",
                "install_source",
            ][..],
        ),
        (
            "environment",
            &[
                "custom_plugins_bucket",
                "project_files_bucket",
                "concurrent_agents_max",
            ][..],
        ),
    ] {
        for key in keys {
            let name = if *key == "concurrent_agents_max" {
                "concurrent_agents_buckets".to_string()
            } else {
                format!("{key}s")
            };
            report[name] = json!(objects(
                conn,
                &format!(
                    "SELECT json_object('bucket',{column}->>'{key}','count',count(*))
 FROM recent WHERE {column}->>'{key}' IS NOT NULL GROUP BY {column}->>'{key}'"
                )
            )?);
        }
    }
    report["startup_ms_buckets"] = json!(buckets(conn, "kind='startup_ms_bucket'")?);
    report["peak_ram_buckets"] = json!(buckets(conn, "kind='peak_ram_bucket'")?);
    Ok(report)
}

fn percent(n: u64, d: u64) -> f64 {
    if d == 0 {
        0.0
    } else {
        (1000.0 * n as f64 / d as f64).round() / 10.0
    }
}

pub(super) fn funnel(conn: &Connection) -> Result<Value, StorageError> {
    let (total, engaged): (u64, u64) = conn.query_row(
        "SELECT count(*),count(*) FILTER(WHERE is_engaged)
 FROM launches",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let updates: u64 = conn.query_row(
        "SELECT coalesce(sum(n),0) FROM metrics WHERE kind='update_applied'",
        [],
        |r| r.get(0),
    )?;
    let mut stmt = conn.prepare(
        "SELECT count(DISTINCT m.install_id),count(DISTINCT prev.install_id)
 FROM launches JOIN funnel_steps m USING(install_id)
 LEFT JOIN funnel_steps prev ON prev.install_id=m.install_id AND prev.kind=?2
 WHERE m.kind=?1",
    )?;
    let mut counts = [0u64; 10];
    let mut steps = Vec::new();
    // Onboarding paths branch after launch. Post-turn milestones are independent.
    for (i, key) in STEPS.iter().enumerate() {
        let previous = match i {
            0..=3 => 0,
            4 | 5 => i - 1,
            _ => 5,
        };
        // Conversion only includes installs that also reached the previous step.
        let (n, both): (u64, u64) =
            stmt.query_row([*key, STEPS[previous]], |r| Ok((r.get(0)?, r.get(1)?)))?;
        counts[i] = n;
        steps.push(json!({"key":key,"count":n,"pct_of_total":percent(n,total),"pct_of_prev":percent(both,counts[previous])}));
    }
    Ok(
        json!({"total_installs":total,"engaged_installs":engaged,"updates_applied":updates,"steps":steps}),
    )
}

use std::collections::BTreeMap;

use chrono::{Datelike, Duration, NaiveDate};
use rusqlite::{params, Connection};

use crate::api::{
    ArchCount, CohortRetention, DailyFeaturePoint, DailyOverviewPoint, FeatureTotals,
    FeaturesResponse, OsCount, OverviewResponse, OverviewSummary, RetentionResponse,
    TimeBucketTotals, VersionCount,
};

use super::super::enums::storage_error::StorageError;

/// Queries the overview statistics window ending on `as_of_day` (inclusive).
pub(in crate::services::storage) fn query_overview(
    conn: &Connection,
    days: u32,
    as_of: NaiveDate,
) -> Result<OverviewResponse, StorageError> {
    let window_start = as_of - Duration::days(i64::from(days.saturating_sub(1)));
    let wau_start = as_of - Duration::days(6);
    let mau_start = as_of - Duration::days(29);

    let as_of_str = format_day(as_of);
    let window_start_str = format_day(window_start);
    let wau_start_str = format_day(wau_start);
    let mau_start_str = format_day(mau_start);

    let dau = query_scalar_u64(
        conn,
        "SELECT COUNT(*) FROM activity WHERE day = ?1",
        params![&as_of_str],
    )?;
    let wau = query_scalar_u64(
        conn,
        "SELECT COUNT(DISTINCT install_id) FROM activity WHERE day >= ?1 AND day <= ?2",
        params![&wau_start_str, &as_of_str],
    )?;
    let mau = query_scalar_u64(
        conn,
        "SELECT COUNT(DISTINCT install_id) FROM activity WHERE day >= ?1 AND day <= ?2",
        params![&mau_start_str, &as_of_str],
    )?;
    let total_installs = query_scalar_u64(conn, "SELECT COUNT(*) FROM people", [])?;
    let engaged_installs =
        query_scalar_u64(conn, "SELECT count(*) FROM people WHERE is_engaged", [])?;
    let session_durations = super::reports::buckets(conn, "kind='session_duration_bucket'")?;
    let (channel, exclude_internal) = filters(conn)?;
    let daily = query_daily_overview(conn, window_start, as_of, &window_start_str, &as_of_str)?;
    let by_version = query_by_version(conn, &window_start_str, &as_of_str)?;
    let by_os = query_by_os(conn, &window_start_str, &as_of_str)?;
    let by_arch = query_by_arch(conn, &window_start_str, &as_of_str)?;
    let time_buckets_minutes = query_time_buckets(conn, &window_start_str, &as_of_str)?;

    let total_active_minutes = time_buckets_minutes.editor
        + time_buckets_minutes.chat
        + time_buckets_minutes.git
        + time_buckets_minutes.board
        + time_buckets_minutes.flow
        + time_buckets_minutes.terminal
        + time_buckets_minutes.other
        + time_buckets_minutes.debug_run;

    Ok(OverviewResponse {
        days,
        session_durations,
        channel,
        exclude_internal,
        summary: OverviewSummary {
            dau,
            wau,
            mau,
            total_installs,
            engaged_installs,
            active_minutes: total_active_minutes,
        },
        daily,
        versions: by_version,
        operating_systems: by_os,
        architectures: by_arch,
        time_buckets: time_buckets_minutes,
    })
}

/// Queries feature usage and anonymous stability error totals for the window ending on `as_of`.
pub(in crate::services::storage) fn query_features(
    conn: &Connection,
    days: u32,
    as_of: NaiveDate,
) -> Result<FeaturesResponse, StorageError> {
    let start = as_of - Duration::days(i64::from(days.saturating_sub(1)));
    let (channel, exclude_internal) = filters(conn)?;
    let mut totals = FeatureTotals::default();
    let mut points = BTreeMap::new();
    let mut stmt = conn.prepare("SELECT day,kind,sum(n) FROM metrics GROUP BY day,kind")?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let day: String = row.get(0)?;
        let point = points.entry(day).or_insert_with(DailyFeaturePoint::default);
        add_feature_total(&mut totals, point, &row.get::<_, String>(1)?, row.get(2)?);
    }
    super::reports::breakdowns(conn, &mut totals)?;
    let daily = iter_days(start, as_of)
        .map(|d| {
            let day = format_day(d);
            let mut point = points.remove(&day).unwrap_or_default();
            point.day = day;
            point
        })
        .collect();
    Ok(FeaturesResponse {
        days,
        channel,
        exclude_internal,
        totals,
        daily,
    })
}

fn filters(conn: &Connection) -> rusqlite::Result<(String, bool)> {
    conn.query_row("SELECT channel,hide FROM selection", [], |r| {
        Ok((r.get(0)?, r.get(1)?))
    })
}

/// Queries weekly D1/D7/D30 retention cohorts for the most recent `weeks` ISO weeks.
pub(in crate::services::storage) fn query_retention(
    conn: &Connection,
    weeks: u32,
    as_of: NaiveDate,
) -> Result<RetentionResponse, StorageError> {
    let current_monday = iso_week_monday(as_of);
    let oldest_monday = current_monday - Duration::weeks(i64::from(weeks.saturating_sub(1)));
    let oldest_str = format_day(oldest_monday);
    let as_of_str = format_day(as_of);

    let mut buckets = BTreeMap::new();
    for offset in 0..weeks {
        let monday = oldest_monday + Duration::weeks(i64::from(offset));
        buckets.insert(monday, (0, [(0, 0); 3]));
    }

    let mut stmt = conn.prepare(
        "SELECT \
             i.first_day, \
             CASE WHEN d1.install_id IS NOT NULL THEN 1 ELSE 0 END, \
             CASE WHEN d7.install_id IS NOT NULL THEN 1 ELSE 0 END, \
             CASE WHEN d30.install_id IS NOT NULL THEN 1 ELSE 0 END \
         FROM people i \
         LEFT JOIN activity d1 \
             ON d1.install_id = i.install_id AND d1.day = date(i.first_day, '+1 day') \
         LEFT JOIN activity d7 \
             ON d7.install_id = i.install_id AND d7.day = date(i.first_day, '+7 days') \
         LEFT JOIN activity d30 \
             ON d30.install_id = i.install_id AND d30.day = date(i.first_day, '+30 days') \
         WHERE i.first_day >= ?1 AND i.first_day <= ?2",
    )?;
    let rows = stmt.query_map(params![&oldest_str, &as_of_str], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, i64>(1)?,
            row.get::<_, i64>(2)?,
            row.get::<_, i64>(3)?,
        ))
    })?;

    for row in rows {
        let (first_day_str, r1, r7, r30) = row?;
        let Ok(first_day) = NaiveDate::parse_from_str(&first_day_str, "%Y-%m-%d") else {
            continue;
        };
        let monday = iso_week_monday(first_day);
        if let Some(entry) = buckets.get_mut(&monday) {
            entry.0 += 1;
            let age = (as_of - first_day).num_days();
            for ((eligible, retained), (day, hit)) in
                entry.1.iter_mut().zip([(1, r1), (7, r7), (30, r30)])
            {
                if age >= day {
                    *eligible += 1;
                    *retained += u64::from(hit > 0);
                }
            }
        }
    }

    let cohorts = buckets
        .into_iter()
        .map(
            |(monday, (size, [(n1, d1), (n7, d7), (n30, d30)]))| CohortRetention {
                cohort_week: monday.format("%G-W%V").to_string(),
                cohort_start_day: format_day(monday),
                installs: size,
                d1_retained: d1,
                d1_rate: retention_rate(d1, n1),
                d7_retained: d7,
                d7_rate: retention_rate(d7, n7),
                d30_retained: d30,
                d30_rate: retention_rate(d30, n30),
            },
        )
        .collect();

    let (channel, exclude_internal) = filters(conn)?;
    Ok(RetentionResponse {
        weeks,
        channel,
        exclude_internal,
        cohorts,
    })
}

fn query_daily_overview(
    conn: &Connection,
    window_start: NaiveDate,
    as_of: NaiveDate,
    window_start_str: &str,
    as_of_str: &str,
) -> Result<Vec<DailyOverviewPoint>, StorageError> {
    let mut dau_by_day: BTreeMap<String, u64> = BTreeMap::new();
    let mut stmt = conn.prepare(
        "SELECT day, COUNT(*) FROM activity \
         WHERE day >= ?1 AND day <= ?2 GROUP BY day",
    )?;
    for row in stmt.query_map(params![window_start_str, as_of_str], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
    })? {
        let (day, count) = row?;
        dau_by_day.insert(day, u64::try_from(count).unwrap_or(0));
    }

    let mut minutes_by_day: BTreeMap<String, u64> = BTreeMap::new();
    let mut mins_stmt = conn.prepare(
        "SELECT day, COALESCE(SUM(minutes), 0) FROM minutes_by_bucket \
         WHERE day >= ?1 AND day <= ?2 GROUP BY day",
    )?;
    for row in mins_stmt.query_map(params![window_start_str, as_of_str], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
    })? {
        let (day, minutes) = row?;
        minutes_by_day.insert(day, u64::try_from(minutes).unwrap_or(0));
    }

    let mut stmt = conn.prepare("SELECT first_day,count(*) FROM people GROUP BY first_day")?;
    let new = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, u64>(1)?)))?
        .collect::<rusqlite::Result<BTreeMap<_, _>>>()?;
    let points = iter_days(window_start, as_of)
        .map(|date| {
            let day = format_day(date);
            let dau = dau_by_day.get(&day).copied().unwrap_or(0);
            let active_minutes = minutes_by_day.get(&day).copied().unwrap_or(0);
            DailyOverviewPoint {
                new_installs: new.get(&day).copied().unwrap_or_default(),
                day,
                active_installs: dau,
                active_minutes,
            }
        })
        .collect();
    Ok(points)
}

fn query_by_version(
    conn: &Connection,
    start: &str,
    end: &str,
) -> Result<Vec<VersionCount>, StorageError> {
    let mut stmt = conn.prepare(
        "WITH latest AS ( \
             SELECT install_id, MAX(day) AS max_day \
             FROM activity WHERE day >= ?1 AND day <= ?2 \
             GROUP BY install_id \
         ) \
         SELECT d.app_version, COUNT(*) AS cnt \
         FROM activity d \
         JOIN latest l ON d.install_id = l.install_id AND d.day = l.max_day \
         GROUP BY d.app_version \
         ORDER BY cnt DESC, d.app_version DESC",
    )?;
    let rows = stmt.query_map(params![start, end], |row| {
        Ok(VersionCount {
            app_version: row.get(0)?,
            active_installs: u64::try_from(row.get::<_, i64>(1)?).unwrap_or(0),
        })
    })?;
    rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
}

fn query_by_os(conn: &Connection, start: &str, end: &str) -> Result<Vec<OsCount>, StorageError> {
    let mut stmt = conn.prepare(
        "WITH latest AS ( \
             SELECT install_id, MAX(day) AS max_day \
             FROM activity WHERE day >= ?1 AND day <= ?2 \
             GROUP BY install_id \
         ) \
         SELECT d.os, COUNT(*) AS cnt \
         FROM activity d \
         JOIN latest l ON d.install_id = l.install_id AND d.day = l.max_day \
         GROUP BY d.os \
         ORDER BY cnt DESC, d.os ASC",
    )?;
    let rows = stmt.query_map(params![start, end], |row| {
        Ok(OsCount {
            os: row.get(0)?,
            active_installs: u64::try_from(row.get::<_, i64>(1)?).unwrap_or(0),
        })
    })?;
    rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
}

fn query_by_arch(
    conn: &Connection,
    start: &str,
    end: &str,
) -> Result<Vec<ArchCount>, StorageError> {
    let mut stmt = conn.prepare(
        "WITH latest AS ( \
             SELECT install_id, MAX(day) AS max_day \
             FROM activity WHERE day >= ?1 AND day <= ?2 \
             GROUP BY install_id \
         ) \
         SELECT d.arch, COUNT(*) AS cnt \
         FROM activity d \
         JOIN latest l ON d.install_id = l.install_id AND d.day = l.max_day \
         GROUP BY d.arch \
         ORDER BY cnt DESC, d.arch ASC",
    )?;
    let rows = stmt.query_map(params![start, end], |row| {
        Ok(ArchCount {
            arch: row.get(0)?,
            active_installs: u64::try_from(row.get::<_, i64>(1)?).unwrap_or(0),
        })
    })?;
    rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
}

fn query_time_buckets(
    conn: &Connection,
    start: &str,
    end: &str,
) -> Result<TimeBucketTotals, StorageError> {
    let mut totals = TimeBucketTotals::default();
    let mut stmt = conn.prepare(
        "SELECT bucket, COALESCE(SUM(minutes), 0) FROM minutes_by_bucket \
         WHERE day >= ?1 AND day <= ?2 GROUP BY bucket",
    )?;
    let rows = stmt.query_map(params![start, end], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
    })?;
    for row in rows {
        let (bucket, minutes_raw) = row?;
        let minutes = u64::try_from(minutes_raw).unwrap_or(0);
        match bucket.as_str() {
            "time_editor" => totals.editor = minutes,
            "time_chat" => totals.chat = minutes,
            "time_git" => totals.git = minutes,
            "time_board" => totals.board = minutes,
            "time_flow" => totals.flow = minutes,
            "time_terminal" => totals.terminal = minutes,
            "time_debug_run" => totals.debug_run = minutes,
            "time_other" => totals.other = minutes,
            _ => {}
        }
    }
    Ok(totals)
}

fn add_feature_total(
    totals: &mut FeatureTotals,
    point: &mut DailyFeaturePoint,
    feature: &str,
    n: u64,
) {
    match feature {
        "agent_claude" | "agent_gemini" | "agent_chatgpt" | "agent_other" => point.agent_turns += n,
        "crash" | "cli_error" | "region_block" => point.errors += n,
        k if k.starts_with("board_") => point.boards += n,
        k if k.starts_with("flow_") => point.flows += n,
        k if k.starts_with("run_") || k.starts_with("test_") || k.starts_with("debug_") => {
            point.run_test_dap += n
        }
        _ => {}
    }
    match feature {
        "agent_claude" => totals.agents.claude += n,
        "agent_gemini" => totals.agents.gemini += n,
        "agent_chatgpt" => totals.agents.chatgpt += n,
        "agent_other" => totals.agents.other += n,
        "subagent" => totals.agents.subagent += n,
        "agent_interrupt" => totals.agents.interrupt += n,
        "edit_accept" => totals.agents.edit_accept += n,
        "edit_rollback" => totals.agents.edit_rollback += n,
        "board_show" => totals.boards.show += n,
        "board_save" => totals.boards.save += n,
        "board_live_preview" => totals.boards.live_preview += n,
        "board_inspector_send" => totals.boards.inspector_send += n,
        "board_network_allow" => totals.boards.network_allow += n,
        "git_commit" => totals.git.commit += n,
        "git_push" => totals.git.push += n,
        "git_merge" => totals.git.merge += n,
        "flow_success" => totals.flows.success += n,
        "flow_fail" => totals.flows.fail += n,
        "flow_taint" => totals.flows.taint += n,
        "flow_remote" => totals.flows.remote += n,
        "run_launch_human" => totals.run_test_dap.run_launch_human += n,
        "run_launch_agent" => totals.run_test_dap.run_launch_agent += n,
        "test_run_human" => totals.run_test_dap.test_run_human += n,
        "test_run_agent" => totals.run_test_dap.test_run_agent += n,
        "test_send_to_agent" => totals.run_test_dap.test_send_to_agent += n,
        "debug_launch_human" => totals.run_test_dap.debug_launch_human += n,
        "debug_launch_agent" => totals.run_test_dap.debug_launch_agent += n,
        "crash" => totals.errors.crash += n,
        "cli_error" => totals.errors.cli_error += n,
        "region_block" => totals.errors.region_block += n,
        "plugin_official" => totals.other.plugin_official += n,
        "update_applied" => totals.other.update_applied += n,
        _ => {}
    }
}

fn query_scalar_u64<P: rusqlite::Params>(
    conn: &Connection,
    sql: &str,
    params: P,
) -> Result<u64, StorageError> {
    let val: i64 = conn.query_row(sql, params, |row| row.get(0))?;
    Ok(u64::try_from(val).unwrap_or(0))
}

fn format_day(date: NaiveDate) -> String {
    date.format("%Y-%m-%d").to_string()
}

fn iso_week_monday(date: NaiveDate) -> NaiveDate {
    let days_from_monday = i64::from(date.weekday().num_days_from_monday());
    date - Duration::days(days_from_monday)
}

fn iter_days(start: NaiveDate, end: NaiveDate) -> impl Iterator<Item = NaiveDate> {
    let count = (end - start).num_days().max(0) + 1;
    (0..count).map(move |offset| start + Duration::days(offset))
}

fn retention_rate(retained: u64, eligible: u64) -> Option<f64> {
    (eligible > 0).then(|| ((retained as f64 / eligible as f64) * 10_000.0).round() / 10_000.0)
}

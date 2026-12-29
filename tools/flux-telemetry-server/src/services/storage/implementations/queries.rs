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
        "SELECT COUNT(*) FROM daily_active WHERE day = ?1",
        params![&as_of_str],
    )?;
    let wau = query_scalar_u64(
        conn,
        "SELECT COUNT(DISTINCT install_id) FROM daily_active WHERE day >= ?1 AND day <= ?2",
        params![&wau_start_str, &as_of_str],
    )?;
    let mau = query_scalar_u64(
        conn,
        "SELECT COUNT(DISTINCT install_id) FROM daily_active WHERE day >= ?1 AND day <= ?2",
        params![&mau_start_str, &as_of_str],
    )?;
    let total_installs = query_scalar_u64(conn, "SELECT COUNT(*) FROM installs", [])?;
    let window_active_installs = query_scalar_u64(
        conn,
        "SELECT COUNT(DISTINCT install_id) FROM daily_active WHERE day >= ?1 AND day <= ?2",
        params![&window_start_str, &as_of_str],
    )?;

    let daily = query_daily_overview(conn, window_start, as_of, &window_start_str, &as_of_str)?;
    let by_version = query_by_version(conn, &window_start_str, &as_of_str)?;
    let by_os = query_by_os(conn, &window_start_str, &as_of_str)?;
    let by_arch = query_by_arch(conn, &window_start_str, &as_of_str)?;
    let time_buckets_minutes = query_time_buckets(conn, &window_start_str, &as_of_str)?;

    let total_active_minutes = time_buckets_minutes.time_editor
        + time_buckets_minutes.time_chat
        + time_buckets_minutes.time_git
        + time_buckets_minutes.time_board
        + time_buckets_minutes.time_flow
        + time_buckets_minutes.time_terminal
        + time_buckets_minutes.time_other;

    Ok(OverviewResponse {
        window_days: days,
        as_of_day: as_of_str,
        summary: OverviewSummary {
            dau,
            wau,
            mau,
            total_installs,
            window_active_installs,
            total_active_minutes,
        },
        daily,
        by_version,
        by_os,
        by_arch,
        time_buckets_minutes,
    })
}

/// Queries feature usage and anonymous stability error totals for the window ending on `as_of`.
pub(in crate::services::storage) fn query_features(
    conn: &Connection,
    days: u32,
    as_of: NaiveDate,
) -> Result<FeaturesResponse, StorageError> {
    let window_start = as_of - Duration::days(i64::from(days.saturating_sub(1)));
    let window_start_str = format_day(window_start);
    let as_of_str = format_day(as_of);

    let mut totals = FeatureTotals::default();
    let mut daily_features_map: BTreeMap<String, BTreeMap<String, u64>> = BTreeMap::new();
    let mut daily_errors_map: BTreeMap<String, BTreeMap<String, u64>> = BTreeMap::new();

    {
        let mut stmt = conn.prepare(
            "SELECT day, feature, events_count FROM daily_features \
             WHERE day >= ?1 AND day <= ?2 ORDER BY day ASC, feature ASC",
        )?;
        let rows = stmt.query_map(params![&window_start_str, &as_of_str], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
            ))
        })?;
        for row in rows {
            let (day, feature, count_raw) = row?;
            let count = u64::try_from(count_raw).unwrap_or(0);
            add_feature_total(&mut totals, &feature, count);
            *daily_features_map
                .entry(day)
                .or_default()
                .entry(feature)
                .or_insert(0) += count;
        }
    }

    {
        let mut stmt = conn.prepare(
            "SELECT day, error_kind, events_count FROM daily_errors \
             WHERE day >= ?1 AND day <= ?2 ORDER BY day ASC, error_kind ASC",
        )?;
        let rows = stmt.query_map(params![&window_start_str, &as_of_str], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
            ))
        })?;
        for row in rows {
            let (day, error_kind, count_raw) = row?;
            let count = u64::try_from(count_raw).unwrap_or(0);
            match error_kind.as_str() {
                "crash" => totals.errors.crash += count,
                "cli_error" => totals.errors.cli_error += count,
                _ => {}
            }
            *daily_errors_map
                .entry(day)
                .or_default()
                .entry(error_kind)
                .or_insert(0) += count;
        }
    }

    let mut daily = Vec::with_capacity(days as usize);
    for day_date in iter_days(window_start, as_of) {
        let day_key = format_day(day_date);
        let features = daily_features_map.remove(&day_key).unwrap_or_default();
        let errors = daily_errors_map.remove(&day_key).unwrap_or_default();
        daily.push(DailyFeaturePoint {
            day: day_key,
            features,
            errors,
        });
    }

    Ok(FeaturesResponse {
        window_days: days,
        as_of_day: as_of_str,
        totals,
        daily,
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

    let mut buckets: BTreeMap<NaiveDate, (u64, u64, u64, u64)> = BTreeMap::new();
    for offset in 0..weeks {
        let monday = oldest_monday + Duration::weeks(i64::from(offset));
        buckets.insert(monday, (0, 0, 0, 0));
    }

    let mut stmt = conn.prepare(
        "SELECT \
             i.first_seen_day, \
             CASE WHEN d1.install_id IS NOT NULL THEN 1 ELSE 0 END, \
             CASE WHEN d7.install_id IS NOT NULL THEN 1 ELSE 0 END, \
             CASE WHEN d30.install_id IS NOT NULL THEN 1 ELSE 0 END \
         FROM installs i \
         LEFT JOIN daily_active d1 \
             ON d1.install_id = i.install_id AND d1.day = date(i.first_seen_day, '+1 day') \
         LEFT JOIN daily_active d7 \
             ON d7.install_id = i.install_id AND d7.day = date(i.first_seen_day, '+7 days') \
         LEFT JOIN daily_active d30 \
             ON d30.install_id = i.install_id AND d30.day = date(i.first_seen_day, '+30 days') \
         WHERE i.first_seen_day >= ?1 AND i.first_seen_day <= ?2",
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
            entry.1 += u64::from(r1 > 0);
            entry.2 += u64::from(r7 > 0);
            entry.3 += u64::from(r30 > 0);
        }
    }

    let cohorts = buckets
        .into_iter()
        .map(|(monday, (size, d1, d7, d30))| CohortRetention {
            cohort_week: monday.format("%G-W%V").to_string(),
            week_start: format_day(monday),
            cohort_size: size,
            d1_retained: d1,
            d1_rate: retention_rate(d1, size),
            d7_retained: d7,
            d7_rate: retention_rate(d7, size),
            d30_retained: d30,
            d30_rate: retention_rate(d30, size),
        })
        .collect();

    Ok(RetentionResponse {
        weeks,
        as_of_day: as_of_str,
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
        "SELECT day, COUNT(*) FROM daily_active \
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
        "SELECT day, COALESCE(SUM(minutes), 0) FROM daily_time_buckets \
         WHERE day >= ?1 AND day <= ?2 GROUP BY day",
    )?;
    for row in mins_stmt.query_map(params![window_start_str, as_of_str], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
    })? {
        let (day, minutes) = row?;
        minutes_by_day.insert(day, u64::try_from(minutes).unwrap_or(0));
    }

    let points = iter_days(window_start, as_of)
        .map(|date| {
            let day = format_day(date);
            let dau = dau_by_day.get(&day).copied().unwrap_or(0);
            let active_minutes = minutes_by_day.get(&day).copied().unwrap_or(0);
            DailyOverviewPoint {
                day,
                dau,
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
             FROM daily_active WHERE day >= ?1 AND day <= ?2 \
             GROUP BY install_id \
         ) \
         SELECT d.app_version, COUNT(*) AS cnt \
         FROM daily_active d \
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
             FROM daily_active WHERE day >= ?1 AND day <= ?2 \
             GROUP BY install_id \
         ) \
         SELECT d.os, COUNT(*) AS cnt \
         FROM daily_active d \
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
             FROM daily_active WHERE day >= ?1 AND day <= ?2 \
             GROUP BY install_id \
         ) \
         SELECT d.arch, COUNT(*) AS cnt \
         FROM daily_active d \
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
        "SELECT bucket, COALESCE(SUM(minutes), 0) FROM daily_time_buckets \
         WHERE day >= ?1 AND day <= ?2 GROUP BY bucket",
    )?;
    let rows = stmt.query_map(params![start, end], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
    })?;
    for row in rows {
        let (bucket, minutes_raw) = row?;
        let minutes = u64::try_from(minutes_raw).unwrap_or(0);
        match bucket.as_str() {
            "time_editor" => totals.time_editor = minutes,
            "time_chat" => totals.time_chat = minutes,
            "time_git" => totals.time_git = minutes,
            "time_board" => totals.time_board = minutes,
            "time_flow" => totals.time_flow = minutes,
            "time_terminal" => totals.time_terminal = minutes,
            "time_other" => totals.time_other = minutes,
            _ => {}
        }
    }
    Ok(totals)
}

fn add_feature_total(totals: &mut FeatureTotals, feature: &str, count: u64) {
    match feature {
        "agent_claude" => totals.agents.agent_claude += count,
        "agent_gemini" => totals.agents.agent_gemini += count,
        "agent_chatgpt" => totals.agents.agent_chatgpt += count,
        "agent_other" => totals.agents.agent_other += count,
        "subagent" => totals.agents.subagent += count,
        "board_show" => totals.boards.board_show += count,
        "board_save" => totals.boards.board_save += count,
        "flow_success" => totals.flows.flow_success += count,
        "flow_fail" => totals.flows.flow_fail += count,
        "flow_taint" => totals.flows.flow_taint += count,
        "flow_remote" => totals.flows.flow_remote += count,
        "region_block" => totals.other.region_block += count,
        "plugin_official" => totals.other.plugin_official += count,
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

fn retention_rate(retained: u64, cohort_size: u64) -> f64 {
    if cohort_size == 0 {
        return 0.0;
    }
    ((retained as f64 / cohort_size as f64) * 10_000.0).round() / 10_000.0
}

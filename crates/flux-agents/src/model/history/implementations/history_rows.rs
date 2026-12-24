//! The lines of the "Sessions" popup: the sessions that match, under the headings of their days.

use flux_agent::SavedSession;
use flux_git_ui::log::local_offset;

use crate::model::console::matches_words;
use crate::model::history::{HistoryRow, SessionAge, seconds};

const DAY: i64 = 86_400;
/// What was worked on this recently isn't "yesterday" after midnight.
const RECENT: i64 = 12 * 3600;

/// The sessions (the latest first) whose title, first prompt or branch has every word of `query`.
pub(crate) fn history_rows(
    sessions: &[SavedSession],
    query: &str,
    now: i64,
    shown: impl Fn(&SavedSession) -> bool,
) -> Vec<HistoryRow> {
    let mut rows = Vec::new();
    let mut last = None;
    for (index, session) in sessions.iter().enumerate() {
        let texts = [
            session.title.as_str(),
            session.prompt.as_deref().unwrap_or_default(),
            session.branch.as_deref().unwrap_or_default(),
        ];
        if !shown(session) || !matches_words(&texts, query) {
            continue;
        }
        let time = seconds(session.modified);
        let age = age_in(now, time, local_offset(now), local_offset(time));
        if last != Some(age) {
            rows.push(HistoryRow::Heading(age));
            last = Some(age);
        }
        rows.push(HistoryRow::Session(index));
    }
    rows
}

/// The session's row nearest to `from` in the direction asked, headings skipped.
pub(crate) fn nearest_session(rows: &[HistoryRow], from: usize, down: bool) -> Option<usize> {
    let is_session = |row: &usize| matches!(rows.get(*row), Some(HistoryRow::Session(_)));
    let from = from.min(rows.len().checked_sub(1)?);
    if down {
        (from..rows.len()).find(is_session)
    } else {
        (0..=from).rev().find(is_session)
    }
}

/// `now_offset` and `time_offset` — the local zone's, seconds east of UTC.
fn age_in(now: i64, time: i64, now_offset: i64, time_offset: i64) -> SessionAge {
    let days = (now + now_offset).div_euclid(DAY) - (time + time_offset).div_euclid(DAY);
    if days <= 0 || now - time < RECENT {
        return SessionAge::Recent;
    }
    match days {
        1 => SessionAge::Yesterday,
        2..7 => SessionAge::Week,
        _ => SessionAge::Earlier,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, UNIX_EPOCH};

    /// 2026-10-09 12:00 UTC.
    const NOW: i64 = 1_791_547_200;

    fn saved(title: &str, ago: i64) -> SavedSession {
        SavedSession {
            id: title.into(),
            agent_id: flux_agent::AgentId::from("claude"),
            title: title.into(),
            prompt: Some("fix the parser".into()),
            branch: None,
            modified: UNIX_EPOCH + Duration::from_secs((NOW - ago) as u64),
            size: None,
            path: None,
        }
    }

    #[test]
    fn days_are_the_local_ones() {
        assert_eq!(age_in(NOW, NOW - 3600, 0, 0), SessionAge::Recent);
        // Before midnight, but a few hours ago.
        let night = NOW - 11 * 3600;
        assert_eq!(age_in(night, night - 3 * 3600, 0, 0), SessionAge::Recent);
        assert_eq!(age_in(NOW, NOW - 20 * 3600, 0, 0), SessionAge::Yesterday);
        // The same twenty hours cross midnight five hours east.
        let evening = NOW + 9 * 3600;
        assert_eq!(
            age_in(evening, evening - 20 * 3600, 0, 0),
            SessionAge::Recent
        );
        assert_eq!(
            age_in(evening, evening - 20 * 3600, 5 * 3600, 5 * 3600),
            SessionAge::Yesterday
        );
        assert_eq!(age_in(NOW, NOW - 6 * DAY, 0, 0), SessionAge::Week);
        assert_eq!(age_in(NOW, NOW - 7 * DAY, 0, 0), SessionAge::Earlier);
    }

    #[test]
    fn rows_stand_under_their_days_and_the_search_looks_into_the_prompt() {
        let sessions = [saved("one", 60), saved("two", 120), saved("old", 30 * DAY)];
        assert_eq!(
            history_rows(&sessions, "", NOW, |_| true),
            [
                HistoryRow::Heading(SessionAge::Recent),
                HistoryRow::Session(0),
                HistoryRow::Session(1),
                HistoryRow::Heading(SessionAge::Earlier),
                HistoryRow::Session(2),
            ]
        );
        assert_eq!(
            history_rows(&sessions, "parser fix", NOW, |_| true).len(),
            5
        );
        assert_eq!(
            history_rows(&sessions, "old", NOW, |_| true),
            [
                HistoryRow::Heading(SessionAge::Earlier),
                HistoryRow::Session(2)
            ]
        );
        assert!(history_rows(&sessions, "", NOW, |_| false).is_empty());
    }

    #[test]
    fn the_selection_steps_over_headings() {
        let rows = [
            HistoryRow::Heading(SessionAge::Recent),
            HistoryRow::Session(0),
            HistoryRow::Heading(SessionAge::Week),
            HistoryRow::Session(1),
        ];
        assert_eq!(nearest_session(&rows, 0, true), Some(1));
        assert_eq!(nearest_session(&rows, 2, true), Some(3));
        assert_eq!(nearest_session(&rows, 2, false), Some(1));
        assert_eq!(nearest_session(&rows, 0, false), None);
        assert_eq!(nearest_session(&rows, 9, false), Some(3));
        assert_eq!(nearest_session(&[], 0, true), None);
    }
}

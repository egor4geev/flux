use std::collections::HashSet;
use std::time::{Duration, SystemTime};

use flux_agent::SavedSession;
use gpui::{App, ElementId};

use crate::agents::api::SessionRef;
use crate::agents::ui::console::{Row, RowId, RowKey, Section};

/// How long "Recent" and "This Week" reach back (the author: "Recent" — 12 hours).
const RECENT: Duration = Duration::from_secs(12 * 60 * 60);

const WEEK: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// The names of a row in its group: a saved session by its id, a live one by its entity and its
/// id once it has one — a session resumed in place, or one that has just got its id, is the
/// same row.
pub(in crate::agents::ui::console) fn row_names(row: &Row, cx: &App) -> Vec<(Section, RowId)> {
    let section = row.key.section;
    let mut names = vec![(section, row.key.id.clone())];
    if let SessionRef::Live(session) = &row.item
        && let Some(id) = session.read(cx).session_id()
    {
        names.push((section, RowId::Saved(id.to_string())));
    }
    names
}

/// A row's element id: its session in its group, not its place — what a row keeps between frames
/// (a question sliding open, its highlight's fade) stays with it as rows come and go above it.
pub(in crate::agents::ui::console) fn row_element_id(key: &RowKey) -> ElementId {
    let group = match key.section {
        Section::Now => "claude-console-now",
        Section::Recent => "claude-console-recent",
        Section::Week => "claude-console-week",
        Section::All => "claude-console-all",
    };
    match &key.id {
        RowId::Live(id) => ElementId::NamedInteger(group.into(), id.as_u64()),
        RowId::Saved(id) => ElementId::NamedChild(Box::new(group.into()), id.clone().into()),
    }
}

/// The history in the console's groups: "Recent" — active in the last 12 hours, "This Week" —
/// before that within 7 days; without the sessions of "Now" and the archived ones. `saved` is the
/// latest first, and so are the groups.
pub(in crate::agents::ui::console) fn group_history<'a>(
    saved: &'a [SavedSession],
    in_now: &HashSet<String>,
    archived: impl Fn(&str) -> bool,
    now: SystemTime,
) -> (Vec<&'a SavedSession>, Vec<&'a SavedSession>) {
    let mut recent = Vec::new();
    let mut week = Vec::new();
    for session in saved {
        if in_now.contains(&session.id) || archived(&session.id) {
            continue;
        }
        let age = now.duration_since(session.modified).unwrap_or_default();
        if age < RECENT {
            recent.push(session);
        } else if age < WEEK {
            week.push(session);
        }
    }
    (recent, week)
}

/// Whether a saved session matches the filter of "All": every word in its title or first prompt.
pub(in crate::agents::ui::console) fn matches_filter(saved: &SavedSession, query: &str) -> bool {
    let haystack = format!(
        "{} {}",
        saved.title.to_lowercase(),
        saved.prompt.as_deref().unwrap_or_default().to_lowercase()
    );
    query
        .split_whitespace()
        .all(|word| haystack.contains(&word.to_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn saved(id: &str, hours_ago: u64, now: SystemTime) -> SavedSession {
        SavedSession {
            id: id.to_string(),
            agent_id: flux_agent::AgentId::from("claude"),
            title: format!("Session {id}"),
            prompt: Some(format!("Prompt of {id}")),
            branch: None,
            modified: now - Duration::from_secs(hours_ago * 3600),
            size: Some(0),
            path: Some(PathBuf::from(format!("/tmp/{id}.jsonl"))),
        }
    }

    #[test]
    fn the_history_splits_into_the_last_twelve_hours_and_the_week() {
        let now = SystemTime::now();
        let sessions = vec![
            saved("a", 1, now),
            saved("live", 2, now),
            saved("b", 11, now),
            saved("half", 13, now),
            saved("archived", 30, now),
            saved("c", 25, now),
            saved("d", 24 * 6, now),
            saved("old", 24 * 8, now),
        ];
        let in_now: HashSet<String> = ["live".to_string()].into();
        let (recent, week) = group_history(&sessions, &in_now, |id| id == "archived", now);
        let ids =
            |group: Vec<&SavedSession>| group.iter().map(|s| s.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(recent), ["a", "b"]);
        assert_eq!(ids(week), ["half", "c", "d"]);
    }

    #[test]
    fn the_filter_takes_every_word_from_the_title_or_the_prompt() {
        let session = saved("redis", 1, SystemTime::now());
        assert!(matches_filter(&session, ""));
        assert!(matches_filter(&session, "session REDIS"));
        assert!(matches_filter(&session, "prompt"));
        assert!(!matches_filter(&session, "session postgres"));
    }
}

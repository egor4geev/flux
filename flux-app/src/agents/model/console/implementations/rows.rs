use std::collections::{HashMap, HashSet};
use std::time::{Duration, SystemTime};

use flux_agent::SavedSession;
use gpui::App;

use crate::agents::api::SessionRef;
use crate::agents::model::console::{Row, RowId, RowKey, Section};
use crate::agents::model::store::{ClaudeStore, ConsoleItem};

/// How long "Recent" and "This Week" reach back (the author: "Recent" — 12 hours).
const RECENT: Duration = Duration::from_secs(12 * 60 * 60);

const WEEK: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// The names of a row in its group: a saved session by its id, a live one by its entity and its
/// id once it has one — a session resumed in place, or one that has just got its id, is the
/// same row.
pub(in crate::agents) fn row_names(row: &Row, cx: &App) -> Vec<(Section, RowId)> {
    let section = row.key.section;
    let mut names = vec![(section, row.key.id.clone())];
    if let SessionRef::Live(session) = &row.item
        && let Some(id) = session.read(cx).session_id()
    {
        names.push((section, RowId::Saved(id.to_string())));
    }
    names
}

/// Checks the active chip while building console rows on the app thread.
/// Whether a session with `agent_id` passes the active agent filter chip.
fn matches_agent(agent_filter: Option<&str>, agent_id: &str) -> bool {
    agent_filter.is_none_or(|wanted| wanted == agent_id)
}

/// Builds the list on the app thread, reading the filter only for an open "All".
/// Every row in its order: "Now", "Recent", "This Week", then "All" when open (filtered).
pub(in crate::agents) fn rows(
    store: &ClaudeStore,
    cx: &App,
    agent_filter: Option<&str>,
    open: (bool, bool, bool),
    show_archived: bool,
    query: &dyn Fn() -> String,
) -> Vec<Row> {
    let (recent_open, week_open, all_open) = open;
    let now_items = store.console(cx);
    let mut in_now: HashSet<String> = HashSet::new();
    let mut rows: Vec<Row> = Vec::new();
    for item in now_items {
        match item {
            ConsoleItem::Live(session) => {
                if let Some(id) = session.read(cx).session_id() {
                    in_now.insert(id.to_string());
                }
                if !matches_agent(agent_filter, session.read(cx).agent_id().as_str()) {
                    continue;
                }
                rows.push(Row {
                    key: RowKey {
                        section: Section::Now,
                        id: RowId::Live(session.entity_id()),
                    },
                    item: SessionRef::Live(session),
                });
            }
            ConsoleItem::Unloaded(saved) => {
                in_now.insert(saved.id.clone());
                if !matches_agent(agent_filter, saved.agent_id.as_str()) {
                    continue;
                }
                rows.push(Row {
                    key: RowKey {
                        section: Section::Now,
                        id: RowId::Saved(saved.id.clone()),
                    },
                    item: SessionRef::Saved(saved),
                });
            }
        }
    }
    let saved = store.saved_sessions().unwrap_or_default();
    let (recent, week) = group_history(
        saved,
        &in_now,
        |id| store.is_archived(id),
        SystemTime::now(),
    );
    let saved_row = |section, saved: &SavedSession| Row {
        key: RowKey {
            section,
            id: RowId::Saved(saved.id.clone()),
        },
        item: SessionRef::Saved(saved.clone()),
    };
    if recent_open {
        rows.extend(
            recent
                .into_iter()
                .filter(|saved| matches_agent(agent_filter, saved.agent_id.as_str()))
                .map(|saved| saved_row(Section::Recent, saved)),
        );
    }
    if week_open {
        rows.extend(
            week.into_iter()
                .filter(|saved| matches_agent(agent_filter, saved.agent_id.as_str()))
                .map(|saved| saved_row(Section::Week, saved)),
        );
    }
    if all_open {
        let query = query();
        rows.extend(
            saved
                .iter()
                .filter(|saved| matches_agent(agent_filter, saved.agent_id.as_str()))
                .filter(|saved| show_archived || !store.is_archived(&saved.id))
                .filter(|saved| matches_filter(saved, &query))
                .map(|saved| saved_row(Section::All, saved)),
        );
    }
    rows
}

/// Counts sessions for the filter chips on the app thread.
pub(in crate::agents) fn agent_counts(
    store: &ClaudeStore,
    cx: &App,
) -> (HashMap<String, usize>, usize) {
    // Count sessions in Now + Recent per agent (matching the mockup).
    let now_items = store.console(cx);
    let mut in_now: HashSet<String> = HashSet::new();
    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut total = 0usize;
    for item in &now_items {
        let aid = match item {
            ConsoleItem::Live(session) => {
                if let Some(id) = session.read(cx).session_id() {
                    in_now.insert(id.to_string());
                }
                session.read(cx).agent_id().as_str().to_string()
            }
            ConsoleItem::Unloaded(saved) => {
                in_now.insert(saved.id.clone());
                saved.agent_id.as_str().to_string()
            }
        };
        *counts.entry(aid).or_default() += 1;
        total += 1;
    }
    let saved = store.saved_sessions().unwrap_or_default();
    let (recent, _) = group_history(
        saved,
        &in_now,
        |id| store.is_archived(id),
        SystemTime::now(),
    );
    for s in recent {
        *counts.entry(s.agent_id.as_str().to_string()).or_default() += 1;
        total += 1;
    }
    (counts, total)
}

/// Counts the history groups on the app thread before drawing their captions.
/// The groups' sizes, also while closed (their rows aren't listed then).
pub(in crate::agents) fn group_counts(
    store: &ClaudeStore,
    cx: &App,
    agent_filter: Option<&str>,
    show_archived: bool,
    saved_count: Option<usize>,
) -> (usize, usize, Option<usize>) {
    let in_now: HashSet<String> = store
        .console(cx)
        .iter()
        .filter_map(|item| match item {
            ConsoleItem::Live(session) => session.read(cx).session_id().map(str::to_string),
            ConsoleItem::Unloaded(saved) => Some(saved.id.clone()),
        })
        .collect();
    let saved = store.saved_sessions().unwrap_or_default();
    let (recent, week) = group_history(
        saved,
        &in_now,
        |id| store.is_archived(id),
        SystemTime::now(),
    );
    let recent_len = recent
        .iter()
        .filter(|s| matches_agent(agent_filter, s.agent_id.as_str()))
        .count();
    let week_len = week
        .iter()
        .filter(|s| matches_agent(agent_filter, s.agent_id.as_str()))
        .count();
    let all = saved
        .iter()
        .filter(|saved| matches_agent(agent_filter, saved.agent_id.as_str()))
        .filter(|saved| show_archived || !store.is_archived(&saved.id))
        .count();
    (recent_len, week_len, saved_count.map(|_| all))
}

/// The history in the console's groups: "Recent" — active in the last 12 hours, "This Week" —
/// before that within 7 days; without the sessions of "Now" and the archived ones. `saved` is the
/// latest first, and so are the groups.
fn group_history<'a>(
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
fn matches_filter(saved: &SavedSession, query: &str) -> bool {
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
    fn the_agent_chip_matches_only_the_selected_agent() {
        assert!(matches_agent(None, "claude"));
        assert!(matches_agent(Some("claude"), "claude"));
        assert!(!matches_agent(Some("gemini"), "claude"));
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

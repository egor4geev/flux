//! The plan: the rows of the dialog, newest first, and what they make of the commits.

use std::collections::HashMap;

use flux_git::{RebaseAction, RebaseEntry};

use crate::git::ui::rebase::Row;

// --- The plan: rows of the dialog (newest first) ---

/// The plan for the crate: oldest first.
pub(in crate::git::ui::rebase) fn plan_of(rows: &[Row]) -> Vec<RebaseEntry> {
    rows.iter()
        .rev()
        .map(|row| RebaseEntry {
            oid: row.oid.clone(),
            summary: row.summary.clone(),
            action: row.action,
            message: match row.action {
                RebaseAction::Reword | RebaseAction::Squash => row.message.clone(),
                _ => None,
            },
        })
        .collect()
}

pub(in crate::git::ui::rebase) fn melds(action: RebaseAction) -> bool {
    matches!(action, RebaseAction::Squash | RebaseAction::Fixup)
}

/// Why the plan can't run, if it can't.
pub(in crate::git::ui::rebase) fn problem(rows: &[Row]) -> Option<&'static str> {
    // The oldest commit that stays can't meld into anything.
    let oldest = rows
        .iter()
        .rev()
        .find(|row| row.action != RebaseAction::Drop);
    match oldest {
        None if !rows.is_empty() => Some("Every commit is dropped"),
        Some(row) if melds(row.action) => Some("The oldest commit has nothing to meld into"),
        _ => None,
    }
    .or_else(|| {
        rows.iter()
            .find(|row| {
                row.action == RebaseAction::Reword
                    && row.message.as_deref().is_none_or(|m| m.trim().is_empty())
            })
            .map(|_| "A reworded commit needs a message")
    })
}

/// The run a melding row belongs to (indices in the list): the commit it melds into (the nearest
/// older one that isn't dropped or melded) and the rows above it up to the newest melding one.
/// `None` — the row doesn't meld, or there is nothing to meld into.
pub(in crate::git::ui::rebase) fn run_of(
    rows: &[Row],
    index: usize,
) -> Option<(usize, Vec<usize>)> {
    if !melds(rows.get(index)?.action) {
        return None;
    }
    let target = (index + 1..rows.len())
        .find(|&at| !melds(rows[at].action) && rows[at].action != RebaseAction::Drop)?;
    let mut members = Vec::new();
    let mut at = target;
    while at > 0
        && matches!(
            rows[at - 1].action,
            RebaseAction::Squash | RebaseAction::Fixup | RebaseAction::Drop
        )
    {
        at -= 1;
        if melds(rows[at].action) {
            members.push(at);
        }
    }
    Some((target, members))
}

/// The messages of a run joined, oldest first, as git joins them for a squash (a fixup's is left
/// out).
fn joined_message(rows: &[Row], target: usize, members: &[usize]) -> String {
    let base = &rows[target];
    let mut parts = vec![match (base.action, &base.message) {
        (RebaseAction::Reword, Some(message)) => message.clone(),
        _ => base.full.clone(),
    }];
    // Members are newest last in `members` order reversed: walk from the target up.
    let mut squashed: Vec<usize> = members
        .iter()
        .copied()
        .filter(|&at| rows[at].action == RebaseAction::Squash)
        .collect();
    squashed.sort_unstable_by(|a, b| b.cmp(a));
    parts.extend(squashed.into_iter().map(|at| rows[at].full.clone()));
    parts
        .iter()
        .map(|part| part.trim_end())
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// After the actions change: each run with a squash keeps its message on its newest squash (a
/// joined one, unless the user wrote their own); other rows lose a squash message.
fn settle_messages(rows: &mut [Row]) {
    let mut holders: HashMap<usize, (String, bool)> = HashMap::new();
    let mut seen = vec![false; rows.len()];
    for index in 0..rows.len() {
        if seen[index] {
            continue;
        }
        let Some((target, members)) = run_of(rows, index) else {
            continue;
        };
        for &at in &members {
            seen[at] = true;
        }
        let Some(&holder) = members
            .iter()
            .filter(|&&at| rows[at].action == RebaseAction::Squash)
            .min()
        else {
            continue;
        };
        // A message the user wrote stays with the run.
        let written = members
            .iter()
            .find(|&&at| rows[at].action == RebaseAction::Squash && rows[at].edited)
            .and_then(|&at| rows[at].message.clone());
        let message = match written {
            Some(message) => (message, true),
            None => (joined_message(rows, target, &members), false),
        };
        holders.insert(holder, message);
    }
    for (index, row) in rows.iter_mut().enumerate() {
        match holders.remove(&index) {
            Some((message, edited)) => {
                row.message = Some(message);
                row.edited = edited;
            }
            None if row.action != RebaseAction::Reword => {
                row.message = None;
                row.edited = false;
            }
            None => {}
        }
    }
}

/// Sets the action of the selected rows. A reword starts with the commit's message.
pub(in crate::git::ui::rebase) fn set_action(
    rows: &mut [Row],
    selected: &[usize],
    action: RebaseAction,
) {
    for &at in selected {
        let Some(row) = rows.get_mut(at) else {
            continue;
        };
        if row.action == action {
            continue;
        }
        row.action = action;
        row.edited = false;
        row.message = (action == RebaseAction::Reword).then(|| row.full.clone());
    }
    settle_messages(rows);
}

/// Moves the selected rows one step up (`up`) or down, keeping their order; returns the new
/// selection, or `None` when they are at the edge.
pub(in crate::git::ui::rebase) fn move_rows(
    rows: &mut [Row],
    selected: &[usize],
    up: bool,
) -> Option<Vec<usize>> {
    let mut selected = selected.to_vec();
    selected.sort_unstable();
    selected.dedup();
    let first = *selected.first()?;
    let last = *selected.last()?;
    if (up && first == 0) || (!up && last + 1 >= rows.len()) {
        return None;
    }
    if up {
        for &at in &selected {
            rows.swap(at - 1, at);
        }
    } else {
        for &at in selected.iter().rev() {
            rows.swap(at, at + 1);
        }
    }
    let moved = selected
        .into_iter()
        .map(|at| if up { at - 1 } else { at + 1 })
        .collect();
    settle_messages(rows);
    Some(moved)
}

/// Moves a row to a place in the list (an index between rows, as before the move); returns its
/// new index.
pub(in crate::git::ui::rebase) fn move_row_to(
    rows: &mut Vec<Row>,
    from: usize,
    to: usize,
) -> usize {
    let row = rows.remove(from);
    let to = if to > from { to - 1 } else { to }.min(rows.len());
    rows.insert(to, row);
    settle_messages(rows);
    to
}

/// The plan of Fixup… / Squash Into…: `oids` move right after `target` (oldest first, as they
/// were) and meld into it; a squash gets `message`. `plan` is oldest first.
pub(in crate::git::ui::rebase) fn meld_plan(
    plan: &[RebaseEntry],
    target: &str,
    oids: &[String],
    squash: bool,
    message: Option<String>,
) -> Option<Vec<RebaseEntry>> {
    let melded: Vec<RebaseEntry> = plan
        .iter()
        .filter(|entry| oids.contains(&entry.oid) && entry.oid != target)
        .cloned()
        .map(|mut entry| {
            entry.action = if squash {
                RebaseAction::Squash
            } else {
                RebaseAction::Fixup
            };
            entry.message = None;
            entry
        })
        .collect();
    if melded.is_empty() || melded.len() != oids.iter().filter(|oid| *oid != target).count() {
        return None;
    }
    let mut rest: Vec<RebaseEntry> = plan
        .iter()
        .filter(|entry| !oids.contains(&entry.oid) || entry.oid == target)
        .cloned()
        .collect();
    let at = rest.iter().position(|entry| entry.oid == target)?;
    let count = melded.len();
    rest.splice(at + 1..at + 1, melded);
    if squash && let Some(last) = rest.get_mut(at + count) {
        last.message = message;
    }
    Some(rest)
}

/// The plan of Drop Commits: `oids` dropped, the rest picked.
pub(in crate::git::ui::rebase) fn drop_plan(
    plan: &[RebaseEntry],
    oids: &[String],
) -> Vec<RebaseEntry> {
    plan.iter()
        .cloned()
        .map(|mut entry| {
            if oids.contains(&entry.oid) {
                entry.action = RebaseAction::Drop;
            }
            entry
        })
        .collect()
}

pub(in crate::git::ui::rebase) fn short(oid: &str) -> &str {
    &oid[..oid.len().min(8)]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(oid: &str, action: RebaseAction) -> Row {
        Row {
            oid: oid.into(),
            summary: format!("{oid} summary"),
            action,
            message: None,
            edited: false,
            full: format!("{oid} message"),
            author: "A".into(),
            time: 0,
        }
    }

    /// Rows newest first: c, b, a.
    fn rows() -> Vec<Row> {
        vec![
            row("c", RebaseAction::Pick),
            row("b", RebaseAction::Pick),
            row("a", RebaseAction::Pick),
        ]
    }

    fn oids(plan: &[RebaseEntry]) -> Vec<&str> {
        plan.iter().map(|entry| entry.oid.as_str()).collect()
    }

    #[test]
    fn the_plan_is_oldest_first() {
        let mut rows = rows();
        set_action(&mut rows, &[0], RebaseAction::Reword);
        let plan = plan_of(&rows);
        assert_eq!(oids(&plan), ["a", "b", "c"]);
        assert_eq!(plan[2].action, RebaseAction::Reword);
        assert_eq!(plan[2].message.as_deref(), Some("c message"));
    }

    #[test]
    fn the_oldest_commit_cannot_meld() {
        let mut rows = rows();
        assert_eq!(problem(&rows), None);
        set_action(&mut rows, &[2], RebaseAction::Fixup);
        assert!(problem(&rows).is_some());
        // Dropped below it: still nothing to meld into.
        let mut rows = rows_with(&[RebaseAction::Squash, RebaseAction::Drop]);
        assert!(problem(&rows).is_some());
        set_action(&mut rows, &[1], RebaseAction::Pick);
        assert_eq!(problem(&rows), None);
    }

    fn rows_with(actions: &[RebaseAction]) -> Vec<Row> {
        actions
            .iter()
            .enumerate()
            .map(|(at, action)| row(&format!("r{at}"), *action))
            .collect()
    }

    #[test]
    fn everything_dropped_is_a_problem() {
        let mut rows = rows();
        set_action(&mut rows, &[0, 1, 2], RebaseAction::Drop);
        assert_eq!(problem(&rows), Some("Every commit is dropped"));
    }

    #[test]
    fn an_empty_reword_is_a_problem() {
        let mut rows = rows();
        set_action(&mut rows, &[1], RebaseAction::Reword);
        rows[1].message = Some("  ".into());
        assert!(problem(&rows).is_some());
    }

    #[test]
    fn a_squash_joins_messages_oldest_first() {
        let mut rows = rows();
        set_action(&mut rows, &[0, 1], RebaseAction::Squash);
        // The newest squash holds the message of the run onto `a`.
        assert_eq!(
            rows[0].message.as_deref(),
            Some("a message\n\nb message\n\nc message")
        );
        assert_eq!(rows[1].message, None);
        // A fixup's message is left out.
        set_action(&mut rows, &[1], RebaseAction::Fixup);
        assert_eq!(rows[0].message.as_deref(), Some("a message\n\nc message"));
        // Back to pick: no squash message.
        set_action(&mut rows, &[0], RebaseAction::Pick);
        assert_eq!(rows[0].message, None);
    }

    #[test]
    fn a_written_squash_message_stays() {
        let mut rows = rows();
        set_action(&mut rows, &[0], RebaseAction::Squash);
        rows[0].message = Some("mine".into());
        rows[0].edited = true;
        set_action(&mut rows, &[1], RebaseAction::Squash);
        assert_eq!(rows[0].message.as_deref(), Some("mine"));
    }

    #[test]
    fn drops_in_a_run_do_not_break_it() {
        let mut rows = rows_with(&[RebaseAction::Squash, RebaseAction::Drop, RebaseAction::Pick]);
        settle_messages(&mut rows);
        assert_eq!(run_of(&rows, 0), Some((2, vec![0])));
        assert_eq!(rows[0].message.as_deref(), Some("r2 message\n\nr0 message"));
    }

    #[test]
    fn rows_move_together() {
        let mut rows = rows();
        assert_eq!(move_rows(&mut rows, &[0], true), None);
        assert_eq!(move_rows(&mut rows, &[0, 1], false), Some(vec![1, 2]));
        assert_eq!(
            rows.iter().map(|row| row.oid.as_str()).collect::<Vec<_>>(),
            ["a", "c", "b"]
        );
        assert_eq!(move_rows(&mut rows, &[1, 2], false), None);
    }

    #[test]
    fn a_row_moves_to_a_place() {
        let mut rows = rows();
        assert_eq!(move_row_to(&mut rows, 0, 3), 2);
        assert_eq!(
            rows.iter().map(|row| row.oid.as_str()).collect::<Vec<_>>(),
            ["b", "a", "c"]
        );
        assert_eq!(move_row_to(&mut rows, 2, 0), 0);
        assert_eq!(
            rows.iter().map(|row| row.oid.as_str()).collect::<Vec<_>>(),
            ["c", "b", "a"]
        );
    }

    fn entry(oid: &str) -> RebaseEntry {
        RebaseEntry {
            oid: oid.into(),
            summary: oid.into(),
            action: RebaseAction::Pick,
            message: None,
        }
    }

    #[test]
    fn melded_commits_follow_their_target() {
        let plan: Vec<_> = ["a", "b", "c", "d"].map(entry).into();
        // d and b into a (oids newest first).
        let melded = meld_plan(&plan, "a", &["d".into(), "b".into()], false, None).unwrap();
        assert_eq!(oids(&melded), ["a", "b", "d", "c"]);
        assert_eq!(melded[1].action, RebaseAction::Fixup);
        assert_eq!(melded[2].action, RebaseAction::Fixup);
        assert_eq!(melded[3].action, RebaseAction::Pick);
        // A squash: its message on the last melded commit.
        let squashed = meld_plan(&plan, "b", &["c".into()], true, Some("both".into())).unwrap();
        assert_eq!(oids(&squashed), ["a", "b", "c", "d"]);
        assert_eq!(squashed[2].action, RebaseAction::Squash);
        assert_eq!(squashed[2].message.as_deref(), Some("both"));
        // A commit that isn't in the plan.
        assert_eq!(meld_plan(&plan, "a", &["x".into()], false, None), None);
    }

    #[test]
    fn dropped_commits_are_marked() {
        let plan: Vec<_> = ["a", "b", "c"].map(entry).into();
        let dropped = drop_plan(&plan, &["b".into()]);
        assert_eq!(
            dropped.iter().map(|entry| entry.action).collect::<Vec<_>>(),
            [RebaseAction::Pick, RebaseAction::Drop, RebaseAction::Pick]
        );
    }
}

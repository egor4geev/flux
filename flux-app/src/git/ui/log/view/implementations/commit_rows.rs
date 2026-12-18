//! The rows of commits: the selection's background, rows that moved, new commits, the font.

use std::collections::{HashMap, HashSet};

use flux_git::LogCommit;
use gpui::prelude::*;
use gpui::{AnyElement, ElementId, FontWeight};

use crate::base::motion::{self, TransitionExt};
use crate::base::theme::{self, UiColors};

/// A selected row's background, [`motion::FADE`]-ing between the focused and the unfocused list's
/// colors as focus leaves and comes back. `id` names the row's item (a commit, a path) and is
/// drawn only while it is selected: a selection moved to another row shows there at once.
pub(crate) fn selected_bg<E: Styled + IntoElement + 'static>(
    row: E,
    id: impl Into<ElementId>,
    focused: bool,
    ui: UiColors,
) -> AnyElement {
    let color = if focused {
        ui.list_selected
    } else {
        ui.list_selected_inactive
    };
    row.with_transition(id, color, motion::FADE, |row, color| row.bg(color))
        .into_any_element()
}

/// Where each row of `old` is among `new`, by commit: `None` for a commit that is gone.
pub(in crate::git::ui::log::view) fn moved_rows(
    old: &[LogCommit],
    new: &[LogCommit],
) -> Vec<Option<usize>> {
    let at: HashMap<&str, usize> = new
        .iter()
        .enumerate()
        .map(|(index, commit)| (commit.oid.as_str(), index))
        .collect();
    old.iter()
        .map(|commit| at.get(commit.oid.as_str()).copied())
        .collect()
}

/// The commits of `new` that `old` doesn't have, in their order.
pub(in crate::git::ui::log::view) fn new_commits<'a>(
    old: &[LogCommit],
    new: &'a [LogCommit],
) -> Vec<&'a str> {
    let known: HashSet<&str> = old.iter().map(|commit| commit.oid.as_str()).collect();
    new.iter()
        .map(|commit| commit.oid.as_str())
        .filter(|oid| !known.contains(oid))
        .collect()
}

/// The font of a commit's summary in its row: the UI font, a little heavier for HEAD.
pub(in crate::git::ui::log::view) fn summary_font(head: bool) -> gpui::Font {
    let mut summary = gpui::font(theme::UI_FONT);
    if head {
        summary.weight = FontWeight::MEDIUM;
    }
    summary
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commits(oids: &[&str]) -> Vec<LogCommit> {
        oids.iter()
            .map(|oid| LogCommit {
                oid: oid.to_string(),
                parents: Vec::new(),
                summary: String::new(),
                author: String::new(),
                author_email: String::new(),
                author_time: 0,
                committer: String::new(),
                commit_time: 0,
            })
            .collect()
    }

    #[test]
    fn a_reading_that_replaces_the_rows_finds_their_commits() {
        // A commit on top, `b` amended into `b2`, `d` fetched in between.
        let old = commits(&["a", "b", "c"]);
        let new = commits(&["n", "a", "b2", "d", "c"]);
        assert_eq!(moved_rows(&old, &new), [Some(1), None, Some(4)]);
        assert_eq!(new_commits(&old, &new), ["n", "b2", "d"]);
        assert!(new_commits(&new, &new).is_empty(), "a refresh with no news");
    }
}

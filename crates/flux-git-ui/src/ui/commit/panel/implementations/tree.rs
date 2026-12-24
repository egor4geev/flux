//! The list of changes: its rows, what is open in it, the selection and the checkboxes.

use crate::model::commit::panel::{
    RepoLabel, Row, RowKey, RowKind, aggregate, build_rows, checkable, places, rows_under,
};
use crate::ui::commit::panel::{Collapse, CommitPanel, Expand, ToggleChecked};
use crate::{Change, CheckState};
use flux_base::motion::{self};
use gpui::{App, Context, ScrollStrategy, Window};
use std::collections::HashSet;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Rows arriving together unfold one after another, this far apart, at most [`ARRIVAL_CAP`] rows' worth.
const ARRIVAL_STEP: Duration = Duration::from_millis(16);

const ARRIVAL_CAP: usize = 12;

impl CommitPanel {
    /// The changes changed (git's status, Claude's changelists): the rows are rebuilt, and those
    /// that weren't there before — or were under another node (a file entering a changelist) —
    /// unfold as they arrive, one after another. Not while the status is still coming in: then the
    /// list simply shows.
    pub(in crate::ui::commit::panel) fn changes_changed(&mut self, cx: &mut Context<Self>) {
        let before = (self.rows_settled && motion::enabled())
            .then(|| places(&self.rows).into_iter().collect::<HashSet<_>>());
        self.rebuild(cx);
        self.rows_settled = self.status_loaded(cx);
        self.arrivals
            .retain(|_, since| motion::running(*since, motion::SMOOTH));
        let Some(before) = before else {
            return;
        };
        let now = Instant::now();
        let arrived = places(&self.rows)
            .into_iter()
            .filter(|place| !before.contains(place));
        for (index, (key, _)) in arrived.enumerate() {
            let delay = motion::stagger(index, ARRIVAL_STEP, ARRIVAL_CAP);
            self.arrivals.insert(key, now + delay);
        }
    }

    /// Git's status is in for every repository.
    pub(in crate::ui::commit::panel) fn status_loaded(&self, cx: &App) -> bool {
        let git = self.git.read(cx);
        !git.is_discovering()
            && git
                .repos()
                .iter()
                .all(|repo| repo.status.branch != Default::default())
    }

    pub(in crate::ui::commit::panel) fn rebuild(&mut self, cx: &mut Context<Self>) {
        self.stashes = self.git.update(cx, |git, cx| {
            (0..git.repos().len())
                .filter_map(|repo| git.stashes(repo, cx))
                .map(|stashes| stashes.len())
                .sum()
        });
        let git = self.git.read(cx);
        let changes = git.changes();
        if self.changes != changes {
            self.problem = None;
        }
        self.changes = changes;
        let repos: Vec<RepoLabel> = git
            .repos()
            .iter()
            .map(|entry| RepoLabel {
                name: entry
                    .repo
                    .work_dir
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                branch: entry.status.branch.label(),
            })
            .collect();
        self.rows = build_rows(
            &self.changes,
            &repos,
            self.group_by_directory,
            &self.collapsed,
            &self.claude_groups,
        );
        self.disclosure
            .rows_changed(|key| rows_under(&self.rows, key));
        self.follow_merge(cx);
        self.follow_template(cx);
        self.check_stopped_sessions(cx);
        // A selected file hidden in a collapsed node: the node is selected; one that went away
        // (committed, rolled back): nothing is.
        if self.selected_index().is_none() {
            self.selected = match self.selected.take() {
                Some(RowKey::File(path)) => self
                    .changes
                    .iter()
                    .position(|change| change.path == path)
                    .and_then(|index| {
                        self.rows
                            .iter()
                            .filter(|row| row.files.contains(&index))
                            .max_by_key(|row| row.depth)
                    })
                    .map(|row| row.key.clone()),
                _ => None,
            };
        }
        cx.notify();
    }

    pub(in crate::ui::commit::panel) fn selected_index(&self) -> Option<usize> {
        let selected = self.selected.as_ref()?;
        self.rows.iter().position(|row| row.key == *selected)
    }

    pub(in crate::ui::commit::panel) fn selected_row(&self) -> Option<&Row> {
        self.selected_index().map(|index| &self.rows[index])
    }

    pub(in crate::ui::commit::panel) fn select_row(
        &mut self,
        index: usize,
        strategy: ScrollStrategy,
        cx: &mut Context<Self>,
    ) {
        let Some(row) = self.rows.get(index) else {
            return;
        };
        self.selected = Some(row.key.clone());
        self.scroll.scroll_to_item(index, strategy);
        cx.notify();
    }

    pub(in crate::ui::commit::panel) fn move_selection(
        &mut self,
        to: impl FnOnce(Option<usize>, usize) -> usize,
        cx: &mut Context<Self>,
    ) {
        if self.rows.is_empty() {
            return;
        }
        let current = self.selected_index();
        let index = to(current, self.rows.len()).min(self.rows.len() - 1);
        let strategy = match current {
            Some(current) if index < current => ScrollStrategy::Top,
            _ => ScrollStrategy::Bottom,
        };
        self.select_row(index, strategy, cx);
    }

    /// The user opens or closes a node (a click, → / ←, ↵): its chevron turns, the rows it shows
    /// unfold. Expand All and Collapse All don't come here: they simply happen.
    pub(in crate::ui::commit::panel) fn set_expanded(
        &mut self,
        key: &RowKey,
        expanded: bool,
        cx: &mut Context<Self>,
    ) {
        self.disclosure.toggled(key.clone(), expanded);
        if expanded {
            self.collapsed.remove(key);
        } else {
            self.collapsed.insert(key.clone());
        }
        self.rebuild(cx);
    }

    /// → : expands a collapsed node; on an expanded one, goes to its first child.
    pub(in crate::ui::commit::panel) fn expand(
        &mut self,
        _: &Expand,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(index) = self.selected_index() else {
            return;
        };
        let row = self.rows[index].clone();
        if !row.expandable() {
            return;
        }
        if row.expanded {
            self.select_row(index + 1, ScrollStrategy::Bottom, cx);
        } else {
            self.set_expanded(&row.key, true, cx);
        }
    }

    /// ← : collapses an expanded node; otherwise goes to the parent.
    pub(in crate::ui::commit::panel) fn collapse(
        &mut self,
        _: &Collapse,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(index) = self.selected_index() else {
            return;
        };
        let row = self.rows[index].clone();
        if row.expandable() && row.expanded {
            return self.set_expanded(&row.key, false, cx);
        }
        if let Some(parent) = self.rows[..index].iter().rposition(|r| r.depth < row.depth) {
            self.select_row(parent, ScrollStrategy::Top, cx);
        }
    }

    /// Expand All, or Collapse All down to the groups (and repositories).
    pub(in crate::ui::commit::panel) fn set_all_expanded(
        &mut self,
        expanded: bool,
        cx: &mut Context<Self>,
    ) {
        self.collapsed.clear();
        self.rebuild(cx);
        if !expanded {
            let nodes: Vec<RowKey> = self
                .rows
                .iter()
                .filter(|row| matches!(row.kind, RowKind::Dir { .. }))
                .map(|row| row.key.clone())
                .collect();
            self.collapsed.extend(nodes);
            self.rebuild(cx);
        }
    }

    pub(in crate::ui::commit::panel) fn row_state(&self, row: &Row, cx: &App) -> CheckState {
        let git = self.git.read(cx);
        aggregate(
            row.files
                .iter()
                .filter_map(|&index| self.changes.get(index))
                .filter(|change| checkable(change))
                .map(|change| git.check_state(change)),
        )
    }

    /// Whether a row has a checkbox: something under it can go into a commit.
    pub(in crate::ui::commit::panel) fn row_checkable(&self, row: &Row) -> bool {
        row.files
            .iter()
            .filter_map(|&index| self.changes.get(index))
            .any(checkable)
    }

    /// Clicking a checkbox: a checked node is unchecked, anything else is checked wholly.
    pub(in crate::ui::commit::panel) fn toggle_row(
        &mut self,
        key: &RowKey,
        cx: &mut Context<Self>,
    ) {
        let Some(row) = self.rows.iter().find(|row| row.key == *key).cloned() else {
            return;
        };
        let include = self.row_state(&row, cx) != CheckState::Checked;
        let paths: Vec<PathBuf> = row
            .files
            .iter()
            .filter_map(|&index| self.changes.get(index))
            .filter(|change| checkable(change))
            .map(|change| change.path.clone())
            .collect();
        self.git.update(cx, |git, cx| {
            for path in &paths {
                git.set_included(path, include, cx);
            }
        });
    }

    pub(in crate::ui::commit::panel) fn toggle_checked(
        &mut self,
        _: &ToggleChecked,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(key) = self.selected.clone() {
            self.toggle_row(&key, cx);
        }
    }

    /// The changes the operations act on: under the selected row; with nothing selected, the
    /// checked ones.
    pub(in crate::ui::commit::panel) fn target_changes(&self, cx: &App) -> Vec<Change> {
        match self.selected_row() {
            Some(row) => row
                .files
                .iter()
                .filter_map(|&index| self.changes.get(index).cloned())
                .collect(),
            None => {
                let git = self.git.read(cx);
                self.changes
                    .iter()
                    .filter(|change| checkable(change))
                    .filter(|change| git.check_state(change) != CheckState::Unchecked)
                    .cloned()
                    .collect()
            }
        }
    }

    pub(in crate::ui::commit::panel) fn selected_file(&self) -> Option<&Change> {
        match self.selected_row()? {
            Row {
                kind: RowKind::File { .. },
                files,
                ..
            } => self.changes.get(*files.first()?),
            _ => None,
        }
    }
}

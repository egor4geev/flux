use flux_git::Stash;
use gpui::prelude::*;
use gpui::{Context, ScrollStrategy, Window};

use crate::model::stash::{StashKey, StashRow};
use crate::ui::stash::{Collapse, Expand, StashPanel};

impl StashPanel {
    pub(in crate::ui::stash) fn selected_index(&self) -> Option<usize> {
        let selected = self.selected.as_ref()?;
        self.rows.iter().position(|row| row.key == *selected)
    }

    pub(in crate::ui::stash) fn selected_row(&self) -> Option<&StashRow> {
        self.selected_index().map(|index| &self.rows[index])
    }

    pub(in crate::ui::stash) fn select_row(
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

    pub(in crate::ui::stash) fn move_selection(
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

    /// The stash of the selected row (a stash or one of its files) and its repository.
    pub(in crate::ui::stash) fn selected_stash(&self) -> Option<(usize, Stash)> {
        let (repo, oid) = match self.selected.as_ref()? {
            StashKey::Stash(repo, oid)
            | StashKey::File(repo, oid, _)
            | StashKey::Note(repo, oid) => (*repo, oid),
            StashKey::Repo(_) => return None,
        };
        self.find_stash(repo, oid).map(|stash| (repo, stash))
    }

    pub(in crate::ui::stash) fn find_stash(&self, repo: usize, oid: &str) -> Option<Stash> {
        self.lists
            .iter()
            .find(|(index, _, _)| *index == repo)?
            .2
            .iter()
            .find(|stash| stash.oid == oid)
            .cloned()
    }

    /// The repository the selection is in; with nothing selected, the first one with stashes.
    pub(in crate::ui::stash) fn selected_repo(&self) -> Option<usize> {
        self.selected_row().map(StashRow::repo).or_else(|| {
            self.lists
                .iter()
                .find(|(_, _, stashes)| !stashes.is_empty())
                .map(|(repo, _, _)| *repo)
        })
    }

    /// The user opens or closes a node (a click, → / ←, ↵): its chevron turns, the rows it shows
    /// unfold.
    pub(in crate::ui::stash) fn set_expanded(
        &mut self,
        key: &StashKey,
        open: bool,
        cx: &mut Context<Self>,
    ) {
        match key {
            StashKey::Repo(repo) => {
                if open {
                    self.collapsed.remove(repo);
                } else {
                    self.collapsed.insert(*repo);
                }
            }
            StashKey::Stash(repo, oid) => {
                let id = (*repo, oid.clone());
                if open {
                    self.expanded.insert(id.clone());
                    self.load_files(id, cx);
                } else {
                    self.expanded.remove(&id);
                }
            }
            _ => return,
        }
        self.disclosure.toggled(key.clone(), open);
        self.rebuild(cx);
    }

    /// → : opens a stash (its files) or a repository; on an open one, goes to its first child.
    pub(in crate::ui::stash) fn expand(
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

    /// ← : closes an open node; otherwise goes to the parent.
    pub(in crate::ui::stash) fn collapse(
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
}

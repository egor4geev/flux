use flux_git::Stash;
use gpui::{App, Context, Focusable, ScrollStrategy, Window};

use crate::model::stash::{StashKey, StashRow};
use crate::ui::diff_pane::DiffTarget;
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
        self.follow_selection(cx);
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

    /// The stash of the selected row and its repository.
    pub(in crate::ui::stash) fn selected_stash(&self) -> Option<(usize, Stash)> {
        let (repo, oid) = match self.selected.as_ref()? {
            StashKey::Stash(repo, oid) => (*repo, oid),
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

    /// The user opens or closes a repository (a click, → / ←, ↵): its chevron turns, its stashes
    /// unfold.
    pub(in crate::ui::stash) fn set_expanded(
        &mut self,
        repo: usize,
        open: bool,
        cx: &mut Context<Self>,
    ) {
        if open {
            self.collapsed.remove(&repo);
        } else {
            self.collapsed.insert(repo);
        }
        self.disclosure.toggled(StashKey::Repo(repo), open);
        self.rebuild(cx);
    }

    /// → : opens a repository; from a stash, the keys go to its files.
    pub(in crate::ui::stash) fn expand(
        &mut self,
        _: &Expand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.selected.clone() {
            Some(StashKey::Repo(repo)) => self.set_expanded(repo, true, cx),
            Some(StashKey::Stash(..)) => self.focus_files(window, cx),
            None => {}
        }
    }

    /// ← : from the files back to the stashes; there, closes the repository.
    pub(in crate::ui::stash) fn collapse(
        &mut self,
        _: &Collapse,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.focus_handle.is_focused(window) {
            return window.focus(&self.focus_handle);
        }
        let Some(repo) = self.selected_row().map(StashRow::repo) else {
            return;
        };
        if self.lists.len() > 1 && !self.collapsed.contains(&repo) {
            self.set_expanded(repo, false, cx);
            self.selected = Some(StashKey::Repo(repo));
            self.follow_selection(cx);
        }
    }

    pub(in crate::ui::stash) fn focus_files(&mut self, window: &mut Window, cx: &App) {
        if self.files.read(cx).len() > 0 {
            window.focus(&self.files.focus_handle(cx));
        }
    }

    /// What the diff beside the panel compares: the chosen file of the selected stash.
    pub(crate) fn target(&self, cx: &App) -> Option<DiffTarget> {
        let list = self.files.read(cx);
        let file = list.chosen()?;
        Some(DiffTarget {
            repo: self.shown.as_ref()?.0,
            path: list.absolute(file, cx)?,
            left: file.left.clone(),
            right: file.right.clone(),
        })
    }
}

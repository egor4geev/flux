use flux_git::LogCommit;
use gpui::{ClickEvent, ClipboardItem, Context, ScrollStrategy, Window};

use super::rows_view::PREFETCH;
use crate::model::log::view::{LogScope, LogSelection, history_sides};
use crate::ui::log::view::GitLogView;
use crate::{self as git};

impl GitLogView {
    pub(in crate::ui::log::view) fn select_only(&mut self, index: usize, cx: &mut Context<Self>) {
        if index >= self.commits.len() {
            return;
        }
        self.selected.clear();
        self.selected.insert(index);
        self.cursor = Some(index);
        self.anchor = Some(index);
        self.scroll.scroll_to_item(index, ScrollStrategy::Center);
        self.selection_changed(cx);
        cx.notify();
    }

    /// The keys: the cursor moves by `step` rows (clamped); `extend` — the range from the anchor.
    pub(in crate::ui::log::view) fn move_cursor(
        &mut self,
        step: isize,
        extend: bool,
        cx: &mut Context<Self>,
    ) {
        if self.commits.is_empty() {
            return;
        }
        let last = self.commits.len() - 1;
        let to = match self.cursor {
            Some(at) => (at as isize + step).clamp(0, last as isize) as usize,
            None => 0,
        };
        if extend {
            let anchor = self.anchor.unwrap_or(to);
            self.selected = (anchor.min(to)..=anchor.max(to)).collect();
            self.cursor = Some(to);
            self.scroll.scroll_to_item(to, ScrollStrategy::Top);
            self.selection_changed(cx);
            cx.notify();
        } else {
            self.select_only(to, cx);
        }
        if to + PREFETCH >= self.commits.len() {
            self.load_page(cx);
        }
    }

    pub(in crate::ui::log::view) fn click_row(
        &mut self,
        index: usize,
        event: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle);
        let modifiers = event.modifiers();
        if modifiers.shift {
            let anchor = self.anchor.unwrap_or(index);
            self.selected = (anchor.min(index)..=anchor.max(index)).collect();
            self.cursor = Some(index);
        } else if modifiers.secondary() {
            if !self.selected.remove(&index) {
                self.selected.insert(index);
            }
            self.cursor = Some(index);
            self.anchor = Some(index);
        } else {
            self.selected.clear();
            self.selected.insert(index);
            self.cursor = Some(index);
            self.anchor = Some(index);
            if event.click_count() == 2 {
                self.open_diff(window, cx);
            }
        }
        self.selection_changed(cx);
        cx.notify();
    }

    /// The selection as the operations see it.
    pub fn selection(&self) -> Option<LogSelection> {
        let commits: Vec<LogCommit> = self
            .selected
            .iter()
            .filter_map(|index| self.commits.get(*index).cloned())
            .collect();
        if commits.is_empty() {
            return None;
        }
        let path = self
            .selected
            .first()
            .and_then(|index| self.revisions.get(*index))
            .map(|revision| revision.path.clone());
        Some(LogSelection {
            repo: self.repo,
            commits,
            path,
            in_head: self.in_head(),
        })
    }

    /// Whether the selected commits are all in HEAD's history; `None` — nobody knows.
    fn in_head(&self) -> Option<bool> {
        if self.scope != LogScope::All {
            return Some(true);
        }
        self.selected
            .iter()
            .map(|index| self.reach.mine(*index))
            .try_fold(true, |all, mine| mine.map(|mine| all && mine))
    }

    /// The details follow the selection (a history has the diff instead: `follow_history`).
    pub(in crate::ui::log::view) fn selection_changed(&mut self, cx: &mut Context<Self>) {
        if self.scope != LogScope::All {
            return;
        }
        let oids: Vec<String> = self
            .selected
            .iter()
            .filter_map(|index| self.commits.get(*index))
            .map(|commit| commit.oid.clone())
            .collect();
        let repo = self.repo;
        self.details
            .update(cx, |details, cx| details.show(repo, oids, cx));
    }

    /// ←: the first parent of the commit under the cursor, read further when it isn't here yet.
    pub(in crate::ui::log::view) fn select_parent(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let commit = self.cursor.and_then(|index| self.commits.get(index));
        let parent = commit.and_then(|commit| commit.parents.first().cloned());
        if let Some(parent) = parent {
            self.show_commit(&parent, window, cx);
        }
    }

    pub(in crate::ui::log::view) fn copy_hashes(&mut self, cx: &mut Context<Self>) {
        let hashes: Vec<&str> = self
            .selected
            .iter()
            .filter_map(|index| self.commits.get(*index))
            .map(|commit| commit.oid.as_str())
            .collect();
        if !hashes.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(hashes.join("\n")));
        }
    }

    /// A history's diff: the file in the selected commit against its parent.
    pub(in crate::ui::log::view) fn open_diff(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(index) = self.cursor.filter(|index| self.selected.contains(index)) else {
            return;
        };
        let (Some(commit), Some(revision)) = (self.commits.get(index), self.revisions.get(index))
        else {
            return;
        };
        let Some(path) = self.scope.path().and_then(|path| {
            Some(
                self.git
                    .read(cx)
                    .repos()
                    .get(self.repo)?
                    .repo
                    .absolute(path),
            )
        }) else {
            return;
        };
        let (left, right) = history_sides(commit, revision);
        window.dispatch_action(
            Box::new(git::OpenCompareDiff {
                repo: self.repo,
                path,
                left,
                right,
            }),
            cx,
        );
    }
}

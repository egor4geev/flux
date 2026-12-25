use std::path::Path;
use std::rc::Rc;

use flux_git::CommitInfo;
use gpui::prelude::*;
use gpui::{
    App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable, ScrollStrategy,
    UniformListScrollHandle, Window,
};

use crate::GitStore;
use crate::api::CompareEvent;
use crate::commit_details::CommitDetailsView;
use crate::ui::changed_files::{ChangedFiles, ChangedFilesEvent};
use crate::ui::compare::{CommitRow, CompareDialog, Loading, Tab, step_commit};
use crate::ui::diff_pane::{DiffPane, DiffPaneEvent, DiffTarget};
use flux_editor::Editor;

impl EventEmitter<DismissEvent> for CompareDialog {}

impl EventEmitter<CompareEvent> for CompareDialog {}

impl CompareDialog {
    /// `target` with the current branch, or (`with_current` is off) with the working copy.
    pub fn new(
        git: Entity<GitStore>,
        repo: usize,
        target: String,
        with_current: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let right = with_current.then(|| {
            let branch = git.read(cx).current_branch(repo);
            branch.unwrap_or_else(|| "HEAD".into())
        });
        let details = cx.new(|cx| {
            let mut details = CommitDetailsView::new(git.clone(), window, cx);
            details.set_files_first(false, cx);
            details
        });
        let files = cx.new(|cx| ChangedFiles::new(git.clone(), true, cx));
        let diff = cx.new(|cx| DiffPane::new(git.clone(), cx));
        let subscriptions = vec![
            cx.subscribe_in(&files, window, |this, _, event, window, cx| match event {
                ChangedFilesEvent::Chosen => this.follow_file(window, cx),
                ChangedFilesEvent::Open(_) => {
                    this.diff.update(cx, |diff, cx| diff.focus(window, cx))
                }
            }),
            cx.subscribe(&diff, |_, _, event, cx| {
                let DiffPaneEvent::Working(path) = event;
                cx.emit(CompareEvent::Working(path.clone()));
            }),
        ];
        // The workspace hears the question for a working copy after it has subscribed.
        cx.defer_in(window, |this, _, cx| this.load(cx));
        Self {
            git,
            repo,
            left: target,
            tab: match right {
                Some(_) => Tab::Commits,
                None => Tab::Files,
            },
            right,
            commits: Loading::Reading,
            rows: Vec::new(),
            selected: None,
            files_read: Loading::Reading,
            details,
            files,
            diff,
            generation: 0,
            scroll: UniformListScrollHandle::new(),
            segments: Rc::default(),
            menu: None,
            focus_handle: cx.focus_handle(),
            _subscriptions: subscriptions,
        }
    }

    /// The answer to [`CompareEvent::Working`] (`owned` — an editor made for this window).
    pub fn show_working(
        &mut self,
        path: &Path,
        working: Option<Entity<Editor>>,
        owned: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.diff.update(cx, |diff, cx| {
            diff.show_working(path, working, owned, window, cx)
        });
    }

    /// The diff follows the file chosen in the list.
    fn follow_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let list = self.files.read(cx);
        // A folder is chosen: the diff of the last file stays.
        if list.len() > 0 && list.chosen().is_none() {
            return;
        }
        let target = list.chosen().and_then(|file| {
            Some(DiffTarget {
                repo: self.repo,
                path: list.absolute(file, cx)?,
                left: file.left.clone(),
                right: file.right.clone(),
            })
        });
        self.diff
            .update(cx, |diff, cx| diff.show(target, window, cx));
        cx.notify();
    }

    pub(in crate::ui::compare) fn commit_at(&self, row: usize) -> Option<&CommitInfo> {
        let Loading::Ready((left, right)) = &self.commits else {
            return None;
        };
        match self.rows.get(row)? {
            CommitRow::Commit(true, at) => left.get(*at),
            CommitRow::Commit(false, at) => right.get(*at),
            CommitRow::Header(_) | CommitRow::Nothing => None,
        }
    }

    pub(in crate::ui::compare) fn select(&mut self, row: Option<usize>, cx: &mut Context<Self>) {
        self.selected = row;
        let oid = row
            .and_then(|row| self.commit_at(row))
            .map(|commit| commit.oid.clone());
        if let Some(row) = row {
            self.scroll.scroll_to_item(row, ScrollStrategy::Center);
        }
        let repo = self.repo;
        self.details.update(cx, |details, cx| {
            details.show(repo, oid.into_iter().collect(), cx)
        });
        cx.notify();
    }

    /// The commit `oid` in the list, if it is there (the link to a parent).
    pub(in crate::ui::compare) fn select_oid(&mut self, oid: &str, cx: &mut Context<Self>) -> bool {
        let row = (0..self.rows.len())
            .find(|&row| self.commit_at(row).is_some_and(|commit| commit.oid == oid));
        if row.is_some() {
            self.select(row, cx);
        }
        row.is_some()
    }

    // --- Keys ---

    pub(in crate::ui::compare) fn move_selection(&mut self, step: isize, cx: &mut Context<Self>) {
        match self.tab {
            Tab::Files => self
                .files
                .update(cx, |files, cx| files.move_selection(step, cx)),
            Tab::Commits => {
                if let Some(row) = step_commit(&self.rows, self.selected, step) {
                    self.select(Some(row), cx);
                }
            }
        }
    }

    pub(in crate::ui::compare) fn show_tab(
        &mut self,
        tab: Tab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.right.is_none() && tab == Tab::Commits {
            return;
        }
        self.tab = tab;
        self.focus_list(window, cx);
        cx.notify();
    }

    /// The keys go to the list of the open tab.
    pub(in crate::ui::compare) fn focus_list(&self, window: &mut Window, cx: &App) {
        match self.tab {
            Tab::Files => window.focus(&self.files.focus_handle(cx)),
            Tab::Commits => window.focus(&self.focus_handle),
        }
    }

    /// →, ↵: from the list to what it shows.
    pub(in crate::ui::compare) fn focus_shown(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.tab {
            Tab::Files => self.diff.update(cx, |diff, cx| diff.focus(window, cx)),
            Tab::Commits if self.selected.is_some() => {
                self.details
                    .update(cx, |details, cx| details.focus_files(window, cx));
            }
            Tab::Commits => {}
        }
    }

    // --- The sides ---

    pub(in crate::ui::compare) fn pick(
        &mut self,
        left: bool,
        name: Option<String>,
        cx: &mut Context<Self>,
    ) {
        match (left, name) {
            (true, Some(name)) => self.left = name,
            (true, None) => return,
            (false, name) => self.right = name,
        }
        if self.right.is_none() {
            self.tab = Tab::Files;
        }
        self.load(cx);
    }

    pub(in crate::ui::compare) fn swap(&mut self, cx: &mut Context<Self>) {
        // The working copy is always the newer side.
        if let Some(right) = &mut self.right {
            std::mem::swap(&mut self.left, right);
            self.load(cx);
        }
    }
}

impl Focusable for CompareDialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

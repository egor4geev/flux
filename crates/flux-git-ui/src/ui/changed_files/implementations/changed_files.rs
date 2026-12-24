use std::collections::HashSet;
use std::path::PathBuf;

use flux_git::LineCounts;
use gpui::{
    App, ClickEvent, Context, Entity, EventEmitter, FocusHandle, Focusable, ScrollStrategy,
    UniformListScrollHandle, Window,
};

use crate::log_actions::OpenCommitFile;
use crate::model::commit::details::{Row, children_rows, row_depth, tree_rows};
use crate::ui::changed_files::{ChangedFiles, ChangedFilesEvent, ListedFile};
use crate::{self as git, GitStore};
use flux_base::motion::Disclosure;
use flux_base::settings;

impl EventEmitter<ChangedFilesEvent> for ChangedFiles {}

impl ChangedFiles {
    pub(crate) fn new(git: Entity<GitStore>, picks_first: bool, cx: &mut Context<Self>) -> Self {
        Self {
            picks_first,
            git,
            repo: 0,
            files: Vec::new(),
            counts: LineCounts::new(),
            grouped: settings::group_changed_files(cx),
            collapsed: HashSet::new(),
            rows: Vec::new(),
            selected: None,
            scroll: UniformListScrollHandle::new(),
            focus_handle: cx.focus_handle(),
            disclosure: Disclosure::default(),
            menu: None,
        }
    }

    /// Other files: the first one is chosen, or the one chosen before when it is among them.
    pub(crate) fn set_files(
        &mut self,
        repo: usize,
        files: Vec<ListedFile>,
        cx: &mut Context<Self>,
    ) {
        let chosen = self.chosen().map(|file| file.change.path.clone());
        self.repo = repo;
        self.files = files;
        self.counts = LineCounts::new();
        self.menu = None;
        self.disclosure = Disclosure::default();
        self.rebuild();
        self.selected = chosen
            .and_then(|path| self.row_of(&path))
            .or_else(|| self.first_file().filter(|_| self.picks_first));
        self.scroll
            .scroll_to_item(self.selected.unwrap_or(0), ScrollStrategy::Top);
        cx.emit(ChangedFilesEvent::Chosen);
        cx.notify();
    }

    pub(crate) fn set_counts(&mut self, counts: LineCounts, cx: &mut Context<Self>) {
        self.counts = counts;
        cx.notify();
    }

    pub(crate) fn len(&self) -> usize {
        self.files.len()
    }

    /// How many rows there are, folders included: the owner may give the list as much height as they take.
    pub(crate) fn row_count(&self) -> usize {
        self.rows.len()
    }

    pub(crate) fn chosen(&self) -> Option<&ListedFile> {
        match self.selected.and_then(|at| self.rows.get(at))? {
            Row::File { index, .. } => self.files.get(*index),
            Row::Dir { .. } => None,
        }
    }

    /// The absolute path of a file of the list.
    pub(crate) fn absolute(&self, file: &ListedFile, cx: &App) -> Option<PathBuf> {
        let git = self.git.read(cx);
        Some(git.repos().get(self.repo)?.repo.absolute(&file.change.path))
    }

    pub(crate) fn contains_focus(&self, window: &Window, cx: &App) -> bool {
        self.focus_handle.contains_focused(window, cx)
            || self
                .menu
                .as_ref()
                .is_some_and(|menu| menu.menu.focus_handle(cx).contains_focused(window, cx))
    }

    /// The setting may have changed in another list.
    pub(in crate::ui::changed_files) fn follow_grouping(&mut self, cx: &App) {
        let grouped = settings::group_changed_files(cx);
        if grouped != self.grouped {
            let chosen = self.chosen().map(|file| file.change.path.clone());
            self.grouped = grouped;
            self.rebuild();
            self.selected = chosen
                .and_then(|path| self.row_of(&path))
                .or_else(|| self.first_file().filter(|_| self.picks_first));
        }
    }

    pub(crate) fn toggle_grouping(cx: &mut App) {
        settings::set_group_changed_files(!settings::group_changed_files(cx), cx);
        cx.refresh_windows();
    }

    fn rebuild(&mut self) {
        let paths: Vec<&str> = self.files.iter().map(|f| f.change.path.as_str()).collect();
        self.rows = if self.grouped {
            tree_rows(&paths, &self.collapsed)
        } else {
            (0..paths.len())
                .map(|index| Row::File { index, depth: 0 })
                .collect()
        };
        let rows = &self.rows;
        self.disclosure.rows_changed(|dir| children_rows(rows, dir));
    }

    fn row_of(&self, path: &str) -> Option<usize> {
        self.rows.iter().position(
            |row| matches!(row, Row::File { index, .. } if self.files[*index].change.path == path),
        )
    }

    fn first_file(&self) -> Option<usize> {
        self.rows
            .iter()
            .position(|row| matches!(row, Row::File { .. }))
    }

    pub(in crate::ui::changed_files) fn choose(&mut self, at: usize, cx: &mut Context<Self>) {
        if self.selected != Some(at) {
            self.selected = Some(at);
            cx.emit(ChangedFilesEvent::Chosen);
        }
        self.scroll.scroll_to_item(at, ScrollStrategy::Center);
        cx.notify();
    }

    pub(crate) fn move_selection(&mut self, step: isize, cx: &mut Context<Self>) {
        let Some(last) = self.rows.len().checked_sub(1) else {
            return;
        };
        let at = match self.selected {
            Some(at) => (at as isize + step).clamp(0, last as isize) as usize,
            None => 0,
        };
        self.choose(at, cx);
    }

    /// → opens the folder; ← closes it, and on a file goes to its folder.
    pub(in crate::ui::changed_files) fn set_expanded(
        &mut self,
        expanded: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(at) = self.selected.filter(|at| *at < self.rows.len()) else {
            return;
        };
        match self.rows[at].clone() {
            Row::Dir {
                path,
                expanded: open,
                ..
            } if open != expanded => self.toggle_folder(&path, cx),
            Row::File { depth, .. } if !expanded => {
                let folder = (0..at)
                    .rev()
                    .find(|&row| row_depth(&self.rows[row]) < depth);
                if let Some(folder) = folder {
                    self.choose(folder, cx);
                }
            }
            _ => {}
        }
    }

    pub(in crate::ui::changed_files) fn toggle_folder(
        &mut self,
        path: &str,
        cx: &mut Context<Self>,
    ) {
        let open = self.collapsed.remove(path);
        if !open {
            self.collapsed.insert(path.to_string());
        }
        self.disclosure.toggled(path.to_string(), open);
        self.rebuild();
        cx.notify();
    }

    /// Every folder open or closed.
    pub(crate) fn set_all(&mut self, expanded: bool, cx: &mut Context<Self>) {
        self.collapsed.clear();
        if !expanded {
            self.rebuild();
            self.collapsed = self
                .rows
                .iter()
                .filter_map(|row| match row {
                    Row::Dir { path, .. } => Some(path.clone()),
                    Row::File { .. } => None,
                })
                .collect();
        }
        self.rebuild();
        self.selected = self
            .selected
            .map(|at| at.min(self.rows.len().saturating_sub(1)));
        cx.emit(ChangedFilesEvent::Chosen);
        cx.notify();
    }

    pub(in crate::ui::changed_files) fn open(&mut self, cx: &mut Context<Self>) {
        match self.chosen().cloned() {
            Some(file) => cx.emit(ChangedFilesEvent::Open(file)),
            None => self.set_expanded(true, cx),
        }
    }

    /// The chosen file's diff in a tab.
    pub(crate) fn open_tab(&self, file: &ListedFile, window: &mut Window, cx: &mut App) {
        let Some(path) = self.absolute(file, cx) else {
            return;
        };
        window.dispatch_action(
            Box::new(git::OpenCompareDiff {
                repo: self.repo,
                path,
                left: file.left.clone(),
                right: file.right.clone(),
            }),
            cx,
        );
    }

    pub(in crate::ui::changed_files) fn jump_to_source(&self, window: &mut Window, cx: &mut App) {
        let path = self.chosen().and_then(|file| self.absolute(file, cx));
        if let Some(path) = path {
            window.dispatch_action(Box::new(OpenCommitFile { path }), cx);
        }
    }

    pub(in crate::ui::changed_files) fn click(
        &mut self,
        at: usize,
        event: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle);
        self.choose(at, cx);
        match self.rows.get(at).cloned() {
            Some(Row::Dir { path, .. }) => self.toggle_folder(&path, cx),
            Some(Row::File { .. }) if event.click_count() == 2 => self.open(cx),
            _ => {}
        }
    }
}

impl Focusable for ChangedFiles {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

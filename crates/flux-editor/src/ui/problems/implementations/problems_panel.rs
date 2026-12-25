use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::{
    App, ClipboardItem, Context, Entity, EntityId, EventEmitter, FocusHandle, Focusable,
    ScrollStrategy, Subscription, UniformListScrollHandle, Window,
};

use crate::Editor;
use crate::api::{Location, ProblemVisit, ProblemsEvent};
use crate::diagnostics::{Problem, document_problems};
use crate::lsp::LspStore;
use crate::model::problems::{ProblemFiles, ProblemRow, ProblemScope};
use crate::ui::problems::{ProblemsPanel, SeenDocument};
use flux_base::components as ui;

impl EventEmitter<ProblemsEvent> for ProblemsPanel {}

impl Focusable for ProblemsPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

/// The panel shows what the servers are doing.
fn follow(lsp: &Entity<LspStore>, cx: &mut Context<ProblemsPanel>) -> Subscription {
    cx.observe(lsp, |_, _, cx| cx.notify())
}

// --- What the panel knows ---

impl ProblemsPanel {
    pub fn new(
        root: Option<PathBuf>,
        lsp: Entity<LspStore>,
        height: ui::BottomIslandHeight,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            files: ProblemFiles::default(),
            scope: ProblemScope::default(),
            rows: Vec::new(),
            selected: None,
            root,
            _servers: follow(&lsp, cx),
            lsp,
            editor: None,
            active: None,
            seen: Default::default(),
            height,
            resizing: false,
            segments: Default::default(),
            scroll: UniformListScrollHandle::new(),
            focus_handle: cx.focus_handle(),
            menu: None,
        }
    }

    /// Another project in the window: the list starts anew, the caller tells its files.
    pub fn set_project(
        &mut self,
        root: Option<PathBuf>,
        lsp: Entity<LspStore>,
        cx: &mut Context<Self>,
    ) {
        self.files.clear();
        self.seen.clear();
        self.selected = None;
        self.menu = None;
        self.root = root;
        self._servers = follow(&lsp, cx);
        self.lsp = lsp;
        self.rebuild(cx);
    }

    /// Errors and warnings of the project, for the status bar.
    pub fn counts(&self) -> (usize, usize) {
        self.files.counts()
    }

    /// The problems of a file no document shows.
    pub fn set_file(&mut self, path: &Path, problems: Vec<Problem>, cx: &mut Context<Self>) {
        if self.files.set(path, problems) {
            self.rebuild(cx);
        }
    }

    /// Something changed in an open document: its problems, if they did, and the file it is.
    pub fn document_changed(&mut self, editor: &Entity<Editor>, cx: &mut Context<Self>) {
        let document = editor.read(cx);
        let path = document.document.path();
        let revision = document.diagnostics.revision();
        let id = editor.entity_id();
        if self
            .seen
            .get(&id)
            .is_some_and(|seen| seen.revision == revision && seen.path.as_deref() == path)
        {
            return;
        }
        let path: Option<Arc<Path>> = path.map(Arc::from);
        let problems = document_problems(document);
        let seen = SeenDocument {
            path: path.clone(),
            revision,
        };
        let before = self.seen.insert(id, seen).and_then(|seen| seen.path);
        let mut changed = false;
        // Renamed, or saved under another name: no document has the old one.
        if let Some(before) = before.filter(|before| Some(before) != path.as_ref()) {
            changed |= self.files.set(&before, Vec::new());
            self.active = self.active_path(cx);
        }
        if let Some(path) = &path {
            changed |= self.files.set(path, problems);
        }
        if changed {
            self.rebuild(cx);
        }
    }

    /// A document is gone: its file may still have problems ([`Self::set_file`]).
    pub fn document_closed(&mut self, id: EntityId) {
        self.seen.remove(&id);
    }

    /// The document of the tab in front: "This File", and where the arrows go from.
    pub fn set_active_editor(&mut self, editor: Option<&Entity<Editor>>, cx: &mut Context<Self>) {
        self.editor = editor.map(Entity::downgrade);
        let active = self.active_path(cx);
        if self.active != active {
            self.active = active;
            self.rebuild(cx);
        }
    }

    fn active_path(&self, cx: &App) -> Option<Arc<Path>> {
        let editor = self.editor.as_ref()?.upgrade()?;
        editor.read(cx).document.path().map(Arc::from)
    }

    pub(in crate::ui::problems) fn set_scope(
        &mut self,
        scope: ProblemScope,
        cx: &mut Context<Self>,
    ) {
        if self.scope != scope {
            self.scope = scope;
            self.rebuild(cx);
        }
    }

    /// The rows again. A chosen problem that is gone hands the choice to the one in its place.
    fn rebuild(&mut self, cx: &mut Context<Self>) {
        self.rows = self.files.rows(self.scope, self.active.as_deref());
        self.selected = self.selected.take().and_then(|(path, at)| {
            let listed = self.rows.contains(&ProblemRow::File(path.clone()));
            let last = self.files.of(&path).len().checked_sub(1)?;
            listed.then(|| (path, at.min(last)))
        });
        cx.notify();
    }
}

// --- The choice, and going to the code ---

impl ProblemsPanel {
    /// Keyboard focus is in the panel (its menu included).
    pub fn contains_focus(&self, window: &Window, cx: &App) -> bool {
        self.focus_handle.contains_focused(window, cx)
            || self
                .menu
                .as_ref()
                .is_some_and(|open| open.menu.focus_handle(cx).is_focused(window))
    }

    /// The panel takes the keyboard; without a choice it chooses the problem at the caret, or the
    /// first one.
    pub fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus_handle);
        if self.selected.is_none() {
            let caret = self.caret(cx);
            let here = self.active.clone().and_then(|path| {
                let at = self
                    .files
                    .of(&path)
                    .iter()
                    .position(|problem| (problem.line, problem.column) == caret)?;
                Some((path, at))
            });
            match here {
                Some((path, at)) => self.select(path, at, cx),
                None => self.select_row(0, true, cx),
            }
        }
        cx.notify();
    }

    /// The caret of the active document, 1-based.
    fn caret(&self, cx: &App) -> (usize, usize) {
        let Some(editor) = self.editor.as_ref().and_then(|editor| editor.upgrade()) else {
            return (0, 0);
        };
        let document = &editor.read(cx).document;
        let text = document.text();
        let head = document.selection().primary().head.min(text.len_chars());
        let line = text.char_to_line(head);
        (line + 1, head - text.line_to_char(line) + 1)
    }

    fn select(&mut self, path: Arc<Path>, at: usize, cx: &mut Context<Self>) {
        let before = self.selected_row();
        self.selected = Some((path, at));
        if let Some(row) = self.selected_row() {
            // Into view, on the side it is reached from; going up, a file's first problem brings
            // the heading along.
            if before.is_some_and(|before| before < row) {
                self.scroll.scroll_to_item(row, ScrollStrategy::Bottom);
            } else {
                let heading = usize::from(at == 0);
                self.scroll
                    .scroll_to_item(row.saturating_sub(heading), ScrollStrategy::Top);
            }
        }
        cx.notify();
    }

    fn selected_row(&self) -> Option<usize> {
        let (path, at) = self.selected.clone()?;
        let row = ProblemRow::Problem(path, at);
        self.rows.iter().position(|known| *known == row)
    }

    /// Chooses the problem at `row`, or the first one after it (before it, going back).
    fn select_row(&mut self, row: usize, forward: bool, cx: &mut Context<Self>) {
        let problem = |row: &ProblemRow| match row {
            ProblemRow::Problem(path, at) => Some((path.clone(), *at)),
            ProblemRow::File(_) => None,
        };
        let found = if forward {
            self.rows.iter().skip(row).find_map(problem)
        } else {
            self.rows.iter().take(row + 1).rev().find_map(problem)
        };
        if let Some((path, at)) = found {
            self.select(path, at, cx);
        }
    }

    pub(in crate::ui::problems) fn select_next(&mut self, cx: &mut Context<Self>) {
        let row = self.selected_row().map_or(0, |row| row + 1);
        self.select_row(row, true, cx);
    }

    pub(in crate::ui::problems) fn select_previous(&mut self, cx: &mut Context<Self>) {
        match self.selected_row() {
            Some(row) => self.select_row(row.saturating_sub(1), false, cx),
            None => self.select_last(cx),
        }
    }

    pub(in crate::ui::problems) fn select_first(&mut self, cx: &mut Context<Self>) {
        self.select_row(0, true, cx);
    }

    pub(in crate::ui::problems) fn select_last(&mut self, cx: &mut Context<Self>) {
        self.select_row(self.rows.len().saturating_sub(1), false, cx);
    }

    /// The chosen problem and its file.
    fn chosen(&self) -> Option<(&Arc<Path>, &Problem)> {
        let (path, at) = self.selected.as_ref()?;
        Some((path, self.files.of(path).get(*at)?))
    }

    /// Goes to the problem `at` of `path`, which becomes the chosen one.
    pub(in crate::ui::problems) fn open(
        &mut self,
        path: Arc<Path>,
        at: usize,
        visit: ProblemVisit,
        cx: &mut Context<Self>,
    ) {
        self.select(path, at, cx);
        self.open_chosen(visit, cx);
    }

    pub(in crate::ui::problems) fn open_chosen(
        &mut self,
        visit: ProblemVisit,
        cx: &mut Context<Self>,
    ) {
        let Some((path, problem)) = self.chosen() else {
            return;
        };
        let column = problem.column.saturating_sub(1);
        let location = Location {
            path: path.to_path_buf(),
            line: problem.line.saturating_sub(1),
            start: column,
            end: column,
        };
        cx.emit(ProblemsEvent::Open { location, visit });
    }

    /// The arrows, and F2 while the panel is open: from the caret to the next problem of the list.
    pub fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        let caret = self.caret(cx);
        let next = self
            .files
            .next(self.scope, self.active.as_deref(), caret, forward);
        if let Some((path, at)) = next {
            self.open(path, at, ProblemVisit::Explain, cx);
        }
    }

    pub(in crate::ui::problems) fn copy_message(&self, cx: &mut Context<Self>) {
        if let Some((_, problem)) = self.chosen() {
            cx.write_to_clipboard(ClipboardItem::new_string(problem.message.clone()));
        }
    }
}

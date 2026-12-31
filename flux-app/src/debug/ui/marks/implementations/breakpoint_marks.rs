use std::path::{Path, PathBuf};

use flux_dap::BreakpointId;
use gpui::{App, Context, Entity, EntityId};

use crate::debug::Debugger;
use crate::debug::model::breakpoint_texts::{about, sign};
use crate::debug::ui::marks::{BreakpointMarks, MarkedFile};
use crate::editor::Editor;
use crate::editor::api::{BreakpointEvent, BreakpointMark, EditorEvent};

impl BreakpointMarks {
    pub(crate) fn new(debugger: &Entity<Debugger>, cx: &mut Context<Self>) -> Self {
        cx.observe(debugger, |this, _, cx| this.show_all(cx))
            .detach();
        Self {
            debugger: debugger.clone(),
            files: Default::default(),
        }
    }

    /// The gutter of `editor` has breakpoints from now on, until it closes.
    pub(crate) fn follow(&mut self, editor: &Entity<Editor>, cx: &mut Context<Self>) {
        let id = editor.entity_id();
        let events = [
            cx.subscribe(editor, move |this, _, event: &EditorEvent, cx| {
                if *event == EditorEvent::Saved
                    && let Some(path) = this.path(id)
                {
                    this.debugger
                        .update(cx, |debugger, _| debugger.file_saved(&path));
                }
            }),
            cx.subscribe(editor, move |this, _, event: &BreakpointEvent, cx| {
                match event {
                    BreakpointEvent::Clicked { line, alt } => this.clicked(id, *line, *alt, cx),
                    BreakpointEvent::Moved => this.moved(id, cx),
                    // The window has the menu and the settings.
                    BreakpointEvent::Menu { .. } => {}
                }
            }),
            // Under another name the document may be of another debugger, or of none.
            cx.observe(editor, move |this, editor, cx| {
                let file = this.files.get(&id);
                let path = editor.read(cx).document().path();
                if file.is_some_and(|file| file.path.as_deref() != path) {
                    this.show(id, cx);
                }
            }),
            cx.observe_release(editor, move |this, editor, cx| {
                this.files.remove(&id);
                if let Some((path, marks)) = without_edits(editor) {
                    this.stand_without_edits(&path, &marks, cx);
                }
            }),
        ];
        let file = MarkedFile {
            editor: editor.downgrade(),
            path: None,
            _events: events,
        };
        self.files.insert(id, file);
        self.drop_past_the_end(editor, cx);
        self.show(id, cx);
    }

    /// The window closes, and its texts with it.
    pub(crate) fn let_go_of_all(&mut self, cx: &mut Context<Self>) {
        for (_, file) in std::mem::take(&mut self.files) {
            let editor = file.editor.upgrade();
            if let Some((path, marks)) = editor.and_then(|editor| without_edits(editor.read(cx))) {
                self.stand_without_edits(&path, &marks, cx);
            }
        }
    }

    /// The file became shorter while Flux wasn't looking: what is past its end stands at nothing.
    fn drop_past_the_end(&self, editor: &Entity<Editor>, cx: &mut Context<Self>) {
        let document = editor.read(cx).document();
        let Some(path) = document.path().map(Path::to_path_buf) else {
            return;
        };
        // The tab of a file that is gone is empty: its breakpoints wait for the file.
        if !path.exists() {
            return;
        }
        let lines = document.text().len_lines();
        self.debugger.update(cx, |debugger, cx| {
            let left: Vec<_> = (debugger.breakpoints().in_file(&path))
                .filter(|breakpoint| breakpoint.line < lines)
                .map(|breakpoint| (breakpoint.id, breakpoint.line))
                .collect();
            debugger.change_breakpoints(|breakpoints| breakpoints.follow(&path, &left), cx);
        });
    }

    fn show_all(&mut self, cx: &mut Context<Self>) {
        let files: Vec<EntityId> = self.files.keys().copied().collect();
        for id in files {
            self.show(id, cx);
        }
    }

    /// The gutter of a document shows its breakpoints as they are now.
    fn show(&mut self, id: EntityId, cx: &mut Context<Self>) {
        let Some(editor) = self.files.get(&id).and_then(|file| file.editor.upgrade()) else {
            return;
        };
        let path = editor.read(cx).document().path().map(Path::to_path_buf);
        let marks = path
            .as_deref()
            .filter(|path| self.debugger.read(cx).knows(path))
            .map(|path| self.marks(path, cx));
        if let Some(file) = self.files.get_mut(&id) {
            file.path = path;
        }
        editor.update(cx, |editor, cx| editor.set_breakpoints(marks, cx));
    }

    fn marks(&self, path: &Path, cx: &App) -> Vec<BreakpointMark> {
        let debugger = self.debugger.read(cx);
        let breakpoints = debugger.breakpoints();
        let muted = breakpoints.is_muted();
        breakpoints
            .in_file(path)
            .map(|breakpoint| {
                let answer = debugger.answer(breakpoint.id);
                BreakpointMark {
                    id: breakpoint.id.0,
                    line: breakpoint.line,
                    sign: sign(breakpoint, answer),
                    muted,
                    tooltip: about(breakpoint, muted, answer).into(),
                }
            })
            .collect()
    }

    /// The place of a breakpoint: sets it or takes it away; with ⌥ — turns it off and on.
    fn clicked(&mut self, id: EntityId, line: usize, alt: bool, cx: &mut Context<Self>) {
        let Some(path) = self.path(id) else {
            return;
        };
        self.debugger.update(cx, |debugger, cx| {
            debugger.change_breakpoints(
                |breakpoints| {
                    let there = breakpoints.at(&path, line);
                    match there.map(|breakpoint| (breakpoint.id, breakpoint.enabled)) {
                        Some((id, enabled)) if alt => breakpoints.enable(id, !enabled),
                        // There is nothing to turn off.
                        None if alt => false,
                        _ => {
                            breakpoints.toggle(&path, line);
                            true
                        }
                    }
                },
                cx,
            )
        });
    }

    /// An edit moved the breakpoints of a document: they are where its gutter has them.
    fn moved(&mut self, id: EntityId, cx: &mut Context<Self>) {
        let Some(path) = self.path(id) else {
            return;
        };
        let Some(editor) = self.files.get(&id).and_then(|file| file.editor.upgrade()) else {
            return;
        };
        let marks = editor.read(cx).breakpoints().unwrap_or_default().to_vec();
        self.stand(&path, &marks, cx);
    }

    /// The breakpoints of a file are at these lines, and there are no others.
    fn stand(&self, path: &Path, marks: &[BreakpointMark], cx: &mut Context<Self>) {
        let lines: Vec<_> = marks
            .iter()
            .map(|mark| (BreakpointId(mark.id), mark.line))
            .collect();
        self.debugger
            .update(cx, |debugger, cx| debugger.lines_moved(path, &lines, cx));
    }

    fn stand_without_edits(&self, path: &Path, marks: &[BreakpointMark], cx: &mut Context<Self>) {
        self.stand(path, marks, cx);
        self.debugger
            .update(cx, |debugger, _| debugger.file_saved(path));
    }

    fn path(&self, id: EntityId) -> Option<PathBuf> {
        self.files.get(&id)?.path.clone()
    }
}

/// A text closes. If it wasn't saved its edits go with it, and the breakpoints stand where the file on
/// the disk has their lines; without the file they wait for it as they are.
fn without_edits(editor: &Editor) -> Option<(PathBuf, Vec<BreakpointMark>)> {
    let document = editor.document();
    if !document.is_modified() || editor.breakpoints()?.is_empty() {
        return None;
    }
    let path = document.path()?;
    let text = std::fs::read_to_string(path).ok()?;
    Some((path.to_path_buf(), editor.breakpoints_in(&text)))
}

use std::path::PathBuf;
use std::time::Duration;

use flux_run::{FileTargets, RunTarget, TestStatus};
use gpui::{App, Context, Entity, EntityId, EventEmitter, Pixels, Point, SharedString};

use super::looking::PAUSE;
use crate::editor::Editor;
use crate::editor::api::{EditorEvent, GutterMark, GutterMarkState};
use crate::i18n::trf;
use crate::run::RunPanel;
use crate::run::api::MarkClicked;
use crate::run::ui::marks::{MarkedFile, RunMarks};

impl EventEmitter<MarkClicked> for RunMarks {}

impl RunMarks {
    /// `panel` has the runs of the window: the marks show how they do.
    pub(crate) fn new(
        root: Option<PathBuf>,
        panel: &Entity<RunPanel>,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(panel, |this, _, cx| this.show_states(cx))
            .detach();
        Self {
            root,
            panel: panel.clone(),
            files: Default::default(),
        }
    }

    /// Another project in the window: the same text is run in another way there, or not at all.
    pub(crate) fn set_root(&mut self, root: Option<PathBuf>, cx: &mut Context<Self>) {
        self.root = root;
        self.look_again(cx);
    }

    /// The gutter of `editor` has marks from now on, until it closes.
    pub(crate) fn follow(&mut self, editor: &Entity<Editor>, cx: &mut Context<Self>) {
        let id = editor.entity_id();
        let events = [
            cx.subscribe(editor, move |this, _, event, cx| match event {
                EditorEvent::Edited => this.look(id, PAUSE, cx),
                EditorEvent::GutterMarkClicked { index, position } => {
                    this.clicked(id, *index, *position, cx)
                }
                _ => {}
            }),
            // Under another name ("Save As") the document may have something else to run.
            cx.observe(editor, move |this, editor, cx| {
                let file = this.files.get(&id);
                let path = editor.read(cx).document().path();
                if file.is_some_and(|file| file.path.as_deref() != path) {
                    this.look(id, Duration::ZERO, cx);
                }
            }),
            cx.observe_release(editor, move |this, _, _| {
                this.files.remove(&id);
            }),
        ];
        let file = MarkedFile {
            editor: editor.downgrade(),
            path: None,
            targets: FileTargets::default(),
            looking: None,
            _events: events,
        };
        self.files.insert(id, file);
        self.look(id, Duration::ZERO, cx);
    }

    /// The document has `targets`: its marks stand for them from now on.
    pub(in crate::run::ui::marks) fn found(
        &mut self,
        id: EntityId,
        targets: FileTargets,
        cx: &mut Context<Self>,
    ) {
        let marks: Vec<GutterMark> = targets
            .targets
            .iter()
            .map(|target| self.mark(target, target.line, cx))
            .collect();
        let Some(file) = self.files.get_mut(&id) else {
            return;
        };
        file.targets = targets;
        file.looking = None;
        file.editor
            .update(cx, |editor, cx| editor.set_gutter_marks(Some(marks), cx))
            .ok();
    }

    /// The runs went on: the marks show how each of their targets does now.
    fn show_states(&mut self, cx: &mut Context<Self>) {
        for file in self.files.values() {
            if file.targets.targets.is_empty() {
                continue;
            }
            let Some(editor) = file.editor.upgrade() else {
                continue;
            };
            // On the lines where the edits have moved them.
            let marks: Vec<GutterMark> = (file.targets.targets.iter())
                .zip(editor.read(cx).gutter_marks().unwrap_or_default())
                .map(|(target, mark)| self.mark(target, mark.line, cx))
                .collect();
            editor.update(cx, |editor, cx| editor.set_gutter_marks(Some(marks), cx));
        }
    }

    fn mark(&self, target: &RunTarget, line: usize, cx: &App) -> GutterMark {
        let panel = self.panel.read(cx);
        let state = match &target.test {
            Some(test) => match panel.status(test) {
                Some(TestStatus::Running) => GutterMarkState::Running,
                Some(TestStatus::Passed) => GutterMarkState::Passed,
                Some(TestStatus::Failed) => GutterMarkState::Failed,
                Some(TestStatus::Skipped) | None => GutterMarkState::Plain,
            },
            None if panel.is_running(target) => GutterMarkState::Running,
            None => GutterMarkState::Plain,
        };
        let name = &target.name;
        let tooltip: SharedString = match state {
            GutterMarkState::Plain => name.clone().into(),
            GutterMarkState::Running => trf("{0} · Running…", &[name]).into(),
            GutterMarkState::Passed => trf("{0} · Passed", &[name]).into(),
            GutterMarkState::Failed => trf("{0} · Failed", &[name]).into(),
        };
        GutterMark {
            line,
            state,
            tooltip,
        }
    }

    fn clicked(
        &mut self,
        id: EntityId,
        index: usize,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let Some(file) = self.files.get(&id) else {
            return;
        };
        let targets = &file.targets;
        let caret = file.editor.read_with(cx, |editor, _| {
            let document = editor.document();
            document
                .text()
                .char_to_line(document.selection().primary().head)
        });
        if let Some(target) = targets.targets.get(index) {
            cx.emit(MarkClicked {
                target: target.clone(),
                all_tests: targets.all_tests.clone(),
                at_caret: caret.is_ok_and(|line| targets.at(line) == Some(target)),
                position,
            });
        }
    }
}

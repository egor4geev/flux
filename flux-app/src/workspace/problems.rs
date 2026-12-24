//! The Problems panel in the window: what it knows of the files, and going to a problem.

use std::path::PathBuf;

use gpui::prelude::*;
use gpui::{App, Context, Div, Entity, Window};

use super::Workspace;
use super::islands::BottomTool;
use crate::base::components as ui;
use crate::editor::Editor;
use crate::editor::api::{Location, ProblemVisit, ProblemsEvent};
use crate::editor::code_actions::ShowContextActions;
use crate::editor::diagnostics::{NextProblem, PreviousProblem, ToggleProblems};
use crate::editor::lsp::LspStore;
use crate::editor::problems::ProblemsPanel;
use crate::frame::launchpad;

/// The window's handlers. F2 goes through the list while the panel is open; without it, it stays in
/// the document that has the keyboard (from anywhere else, it goes through the list too).
pub(super) fn problem_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(
        cx.listener(|this, _: &ToggleProblems, window, cx| this.toggle_problems(window, cx)),
    )
    .on_action(
        cx.listener(|this, _: &launchpad::ToggleProblems, window, cx| {
            this.switch_problems(window, cx)
        }),
    )
    .capture_action(cx.listener(|this, _: &NextProblem, _, cx| {
        if this.problems_shown() {
            cx.stop_propagation();
            this.step_problems(true, cx)
        }
    }))
    .capture_action(cx.listener(|this, _: &PreviousProblem, _, cx| {
        if this.problems_shown() {
            cx.stop_propagation();
            this.step_problems(false, cx)
        }
    }))
    .on_action(cx.listener(|this, _: &NextProblem, _, cx| this.step_problems(true, cx)))
    .on_action(cx.listener(|this, _: &PreviousProblem, _, cx| this.step_problems(false, cx)))
}

impl Workspace {
    /// The panel of a new window: it redraws the window and reports where to go.
    pub(super) fn build_problems(
        root: Option<PathBuf>,
        lsp: &Entity<LspStore>,
        height: &ui::BottomIslandHeight,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<ProblemsPanel> {
        let problems = cx.new(|cx| ProblemsPanel::new(root, lsp.clone(), height.clone(), cx));
        cx.observe(&problems, |_, _, cx| cx.notify()).detach();
        cx.subscribe_in(&problems, window, |this, _, event, window, cx| {
            this.on_problems_event(event, window, cx)
        })
        .detach();
        problems
    }

    fn on_problems_event(
        &mut self,
        event: &ProblemsEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            ProblemsEvent::Open { location, visit } => {
                self.go_to_problem(location.clone(), *visit, window, cx)
            }
            ProblemsEvent::FocusEditor => self.focus_active(window, cx),
            ProblemsEvent::Hide => self.hide_problems(window, cx),
        }
    }

    // --- The panel ---

    pub(super) fn problems_shown(&self) -> bool {
        !self.covered() && self.bottom_tool() == Some(BottomTool::Problems)
    }

    /// ⌘6, as the Problems tool window of JetBrains IDEs: shows the panel with the keyboard in it;
    /// from the panel, hides it.
    fn toggle_problems(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.problems_shown() && self.problems.read(cx).contains_focus(window, cx) {
            return self.hide_problems(window, cx);
        }
        self.show_problems(window, cx);
    }

    /// The counts of the status bar and the tool's button: the panel shows or hides, whatever has
    /// the keyboard.
    fn switch_problems(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.problems_shown() {
            true => self.hide_problems(window, cx),
            false => self.show_problems(window, cx),
        }
    }

    fn show_problems(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.uncover(window, cx);
        self.open_bottom(BottomTool::Problems);
        self.problems
            .update(cx, |problems, cx| problems.focus(window, cx));
        cx.notify();
    }

    fn hide_problems(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let focused = self.problems.read(cx).contains_focus(window, cx);
        self.problems_open = false;
        if focused || window.focused(cx).is_none() {
            self.focus_active(window, cx);
        }
        cx.notify();
    }

    fn step_problems(&mut self, forward: bool, cx: &mut Context<Self>) {
        self.problems
            .update(cx, |problems, cx| problems.step(forward, cx));
    }

    /// The problem's file with the caret at it and what `visit` shows there.
    fn go_to_problem(
        &mut self,
        location: Location,
        visit: ProblemVisit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let handle = window.window_handle();
        self.open_and(location.path.clone(), true, window, cx, move |this, cx| {
            this.select_location(&location, cx);
            match visit {
                ProblemVisit::Place => {}
                ProblemVisit::Explain => this.explain_problem(cx),
                // The popup stands at the caret: once the document is drawn.
                ProblemVisit::Fix => cx.defer(move |cx| {
                    handle
                        .update(cx, |_, window, _| {
                            window.on_next_frame(|window, cx| {
                                window.dispatch_action(Box::new(ShowContextActions), cx)
                            })
                        })
                        .ok();
                }),
            }
        });
    }

    /// The popup of the problem at the caret, as F2 shows it.
    fn explain_problem(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = self.active_editor() else {
            return;
        };
        editor.update(cx, |editor, cx| {
            let caret = editor.document().selection().primary().head;
            crate::editor::hover::show_problem(editor, caret, cx)
        });
    }

    // --- What it knows ---

    /// The panel hears of a new document's problems, its other name, its end.
    pub(super) fn follow_problems(&mut self, editor: &Entity<Editor>, cx: &mut Context<Self>) {
        cx.observe(editor, |this, editor, cx| {
            this.problems
                .update(cx, |problems, cx| problems.document_changed(&editor, cx))
        })
        .detach();
        let id = editor.entity_id();
        cx.observe_release(editor, move |this, editor, cx| {
            this.problems
                .update(cx, |problems, _| problems.document_closed(id));
            if let Some(path) = editor.document().path() {
                this.closed_files_checked(&[path.to_path_buf()], cx);
            }
        })
        .detach();
    }

    /// The servers or the plugins said something of these files: those no document shows are read
    /// here, an open document tells of itself.
    pub(super) fn closed_files_checked(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        for path in paths {
            let Some(mut problems) = self.lsp.read(cx).closed_file_problems(path, cx) else {
                continue;
            };
            problems.extend(self.plugins.read(cx).closed_file_problems(path));
            self.problems
                .update(cx, |panel, cx| panel.set_file(path, problems, cx));
        }
    }

    /// Another project in the window: its servers, and what the plugins and the open documents
    /// already know.
    pub(super) fn reset_problems(&mut self, cx: &mut Context<Self>) {
        let (root, lsp) = (self.root.clone(), self.lsp.clone());
        let editors = self.editors(cx);
        self.problems.update(cx, |panel, cx| {
            panel.set_project(root, lsp, cx);
            for editor in &editors {
                panel.document_changed(editor, cx);
            }
        });
        let published = self.plugins.read(cx).files_with_problems();
        self.closed_files_checked(&published, cx);
    }

    /// Errors and warnings of the project; `None` — nothing here checks code and nothing was found.
    pub(super) fn problem_counts(&self, cx: &App) -> Option<(usize, usize)> {
        let counts = self.problems.read(cx).counts();
        (counts != (0, 0) || self.lsp.read(cx).has_servers()).then_some(counts)
    }
}

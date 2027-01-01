//! Debugging in the window: the project's breakpoints come with its state and go with its files;
//! their keys, the menu of their place in the gutter, the settings of one at its line, their list.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use gpui::prelude::*;
use gpui::{App, Bounds, Context, Entity, Pixels, Window};

use super::structs::debug_tool::DebugTool;
use super::{Workspace, in_active_workspace};
use crate::base::components as ui;
use crate::base::context_menu::ContextMenu;
use crate::base::contributions::Contributions;
use crate::base::popup::Anchor;
use crate::debug::actions::{self, SetBreakpoint, ShowBreakpoints, ToggleBreakpoint};
use crate::debug::api::{BreakpointField, BreakpointPlace, BreakpointsListEvent, SavedDebug};
use crate::debug::{
    BreakpointMarks, BreakpointSettings, BreakpointsList, BreakpointsWindow, DebugPanel, Debugger,
    SETTINGS_HEIGHT,
};
use crate::editor::Editor;
use crate::editor::api::{BreakpointEvent, Location};
use crate::i18n::tr;
use crate::run::RunPanel;

/// The actions of breakpoints and their keys, once per process: they are about the text in front,
/// wherever the focus is.
fn register_actions(cx: &mut App) {
    static REGISTERED: AtomicBool = AtomicBool::new(false);
    if REGISTERED.swap(true, Ordering::Relaxed) {
        return;
    }
    actions::init(cx);
    cx.on_action(|_: &ToggleBreakpoint, cx| {
        in_active_workspace(cx, |workspace, _, cx| workspace.toggle_breakpoint(cx))
    });
    cx.on_action(|_: &ShowBreakpoints, cx| {
        in_active_workspace(cx, Workspace::show_breakpoints);
    });
    cx.on_action(|asked: &SetBreakpoint, cx| {
        let asked = asked.clone();
        in_active_workspace(cx, move |workspace, window, cx| {
            workspace.set_breakpoint(asked, window, cx)
        })
    });
}

impl Workspace {
    pub(super) fn build_debug(
        root: Option<PathBuf>,
        runs: &Entity<RunPanel>,
        height: &ui::BottomIslandHeight,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> DebugTool {
        register_actions(cx);
        let debugger = cx.new(|_| Debugger::default());
        debugger.update(cx, |debugger, cx| debugger.set_root(root.clone(), cx));
        cx.subscribe_in(&debugger, window, |this, _, event, window, cx| {
            this.on_debugger_event(event, window, cx)
        })
        .detach();
        // The capsule, the strip and the status bar show the session, the console an agent's one.
        cx.observe(&debugger, |this, _, cx| {
            this.publish_live_runs(cx);
            cx.notify()
        })
        .detach();
        cx.observe_global::<Contributions>(|this, cx| {
            this.debug
                .debugger
                .update(cx, |debugger, cx| debugger.look_for_adapters(cx))
        })
        .detach();
        cx.on_app_quit(|this, cx| {
            this.debug.debugger.read(cx).ask_to_end();
            async {}
        })
        .detach();
        let marks = cx.new(|cx| BreakpointMarks::new(&debugger, cx));
        let panel = cx.new(|cx| DebugPanel::new(&debugger, root, height.clone(), window, cx));
        cx.subscribe_in(&panel, window, |this, _, event, window, cx| {
            this.on_debug_panel_event(event, window, cx)
        })
        .detach();
        let known = debugger.downgrade();
        runs.update(cx, |runs, _| {
            runs.set_can_debug(move |config, cx| {
                known
                    .upgrade()
                    .is_some_and(|debugger| debugger.read(cx).adapter_for(config).is_some())
            })
        });
        DebugTool {
            debugger,
            marks,
            panel,
            open: false,
            shown: None,
            real_paths: Default::default(),
        }
    }

    /// What the project of the window kept; nothing — it is new here.
    pub(super) fn restore_debug(&mut self, saved: SavedDebug, cx: &mut Context<Self>) {
        self.debug
            .debugger
            .update(cx, |debugger, cx| debugger.restore(saved, cx));
    }

    /// A file or a folder has another name: its breakpoints stay with it.
    pub(super) fn breakpoints_moved(&mut self, from: &Path, to: &Path, cx: &mut Context<Self>) {
        self.debug.debugger.update(cx, |debugger, cx| {
            debugger.change_breakpoints(|breakpoints| breakpoints.renamed(from, to), cx)
        });
    }

    pub(super) fn breakpoints_deleted(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        self.debug.debugger.update(cx, |debugger, cx| {
            debugger.change_breakpoints(|breakpoints| breakpoints.deleted(paths), cx)
        });
    }

    /// The window's texts close with their edits: the breakpoints stand where the files have them.
    pub(super) fn let_go_of_edits(&mut self, cx: &mut Context<Self>) {
        self.debug
            .marks
            .update(cx, |marks, cx| marks.let_go_of_all(cx));
    }

    /// The gutter of a document has breakpoints from now on.
    pub(super) fn follow_breakpoints(
        &mut self,
        editor: &Entity<Editor>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.debug
            .marks
            .update(cx, |marks, cx| marks.follow(editor, cx));
        // The program may stand in it already.
        self.mark_execution(editor, cx);
        cx.subscribe_in(
            editor,
            window,
            |this, editor, event: &BreakpointEvent, window, cx| {
                if let BreakpointEvent::Menu { line, bounds } = event
                    && let Some(path) = editor.read(cx).document().path()
                {
                    let path = path.to_path_buf();
                    let place = BreakpointPlace { path, line: *line };
                    this.open_breakpoint_menu(place, *bounds, window, cx);
                }
            },
        )
        .detach();
    }

    /// The right button in the breakpoints' place: the settings of the one there, or what can be set.
    fn open_breakpoint_menu(
        &mut self,
        place: BreakpointPlace,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let breakpoints = self.debug.debugger.read(cx).breakpoints();
        if breakpoints.at(&place.path, place.line).is_some() {
            return self.open_breakpoint_settings(place, None, bounds, window, cx);
        }
        let set = |field| SetBreakpoint {
            path: place.path.clone(),
            line: place.line,
            field,
            bounds,
        };
        let menu = cx.new(|cx| {
            ContextMenu::new(window, cx)
                .enter_runs_first()
                .entry(tr("Set Breakpoint"), set(None))
                .entry(tr("With Condition…"), set(Some(BreakpointField::Condition)))
                .entry(tr("With Message…"), set(Some(BreakpointField::Message)))
                .separator()
                .entry(tr("All Breakpoints…"), ShowBreakpoints)
        });
        self.show_menu(menu, bounds.bottom_left(), window, cx);
    }

    /// An item of that menu.
    fn set_breakpoint(
        &mut self,
        asked: SetBreakpoint,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let SetBreakpoint {
            path,
            line,
            field,
            bounds,
        } = asked;
        if field.is_some() {
            let place = BreakpointPlace { path, line };
            return self.open_breakpoint_settings(place, field, bounds, window, cx);
        }
        self.debug.debugger.update(cx, |debugger, cx| {
            debugger.change_breakpoints(
                |breakpoints| {
                    breakpoints.set(&path, line);
                    true
                },
                cx,
            )
        });
    }

    fn open_breakpoint_settings(
        &mut self,
        place: BreakpointPlace,
        field: Option<BreakpointField>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let debugger = self.debug.debugger.clone();
        let editors = self.editors(cx);
        let editor = editors
            .iter()
            .find(|editor| editor.read(cx).document().path() == Some(place.path.as_path()));
        self.toggle_modal(window, cx, |window, cx| {
            let mut settings = BreakpointSettings::new(&debugger, place, field, window, cx);
            if let Some(editor) = editor {
                settings.stay_with_line(editor, cx);
            }
            settings
        });
        let anchor = Anchor {
            x: bounds.left(),
            line_top: bounds.top(),
            line_bottom: bounds.bottom(),
        };
        self.anchor_modal_at_text(Some(anchor), 0., SETTINGS_HEIGHT, window);
    }

    /// ⌘F8: a breakpoint on the caret's line, or none there any more.
    fn toggle_breakpoint(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = self.active_editor() else {
            return;
        };
        let place = caret_place(&editor, cx)
            .filter(|place| self.debug.debugger.read(cx).knows(&place.path));
        match place {
            Some(place) => self.debug.debugger.update(cx, |debugger, cx| {
                debugger.change_breakpoints(
                    |breakpoints| {
                        breakpoints.toggle(&place.path, place.line);
                        true
                    },
                    cx,
                )
            }),
            None => editor.update(cx, |editor, cx| {
                editor.show_status(tr("There is no debugger for this file").into(), cx)
            }),
        }
    }

    /// ⇧⌘F8: the list of all breakpoints; once more closes it.
    fn show_breakpoints(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let debugger = self.debug.debugger.clone();
        let at = self
            .active_editor()
            .and_then(|editor| caret_place(&editor, cx));
        self.toggle_modal(window, cx, |_, cx| {
            let list = cx.new(|cx| BreakpointsList::new(&debugger, at.as_ref(), cx));
            BreakpointsWindow::new(list, cx)
        });
        if let Some(view) = self.modal_view::<BreakpointsWindow>() {
            cx.subscribe_in(
                &view,
                window,
                |this, _, event: &BreakpointsListEvent, window, cx| {
                    if let BreakpointsListEvent::Open(place) = event {
                        let location = Location {
                            path: place.path.clone(),
                            line: place.line,
                            start: 0,
                            end: 0,
                        };
                        this.open_location(location, true, window, cx);
                    }
                },
            )
            .detach();
        }
    }
}

/// The caret's line in its file.
pub(super) fn caret_place(editor: &Entity<Editor>, cx: &App) -> Option<BreakpointPlace> {
    let document = editor.read(cx).document();
    let head = document.selection().primary().head;
    Some(BreakpointPlace {
        path: document.path()?.to_path_buf(),
        line: document.text().char_to_line(head),
    })
}

/// What a debugging session would show, shown by a scenario.
#[cfg(feature = "scenario")]
impl Workspace {
    /// The open text whose file's path ends with `file`.
    pub(crate) fn editor_of(&self, file: &str, cx: &App) -> Option<Entity<Editor>> {
        let mut editors = self.editors(cx).into_iter();
        editors.find(|editor| {
            let path = editor.read(cx).document().path();
            path.is_some_and(|path| path.ends_with(file))
        })
    }

    /// What the debugger says of the breakpoint of a line of the text in front; `false` — there is
    /// none.
    pub(crate) fn answer_breakpoint(
        &mut self,
        line: usize,
        answer: flux_dap::BreakpointAnswer,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(path) = self
            .active_editor()
            .and_then(|editor| Some(editor.read(cx).document().path()?.to_path_buf()))
        else {
            return false;
        };
        self.debug.debugger.update(cx, |debugger, cx| {
            let id = debugger.breakpoints().at(&path, line).map(|there| there.id);
            id.map(|id| debugger.answered(id, answer, cx)).is_some()
        })
    }

    /// The debugging is over.
    pub(crate) fn forget_answers(&mut self, cx: &mut Context<Self>) {
        self.debug
            .debugger
            .update(cx, |debugger, cx| debugger.forget_answers(cx));
    }
}

//! Debugging in the window: its panel under the editor, what starts and stops it, the keys that make
//! the program go.

use std::path::PathBuf;

use flux_dap::{DEBUG_CONFIG_REL_PATH, DebugRequest, DebugStatus, StartStep, Step};
use flux_run::{RunConfig, TestId};
use gpui::prelude::*;
use gpui::{App, Context, Div, Window};

use super::Workspace;
use super::islands::BottomTool;
use crate::base::dialog::Dialog;
use crate::debug::actions as keys;
use crate::debug::api::{DebugPanelEvent, DebuggerEvent};
use crate::debug::{Debugger, Session};
use crate::editor::api::Location;
use crate::i18n::{tr, trf};
use crate::run::api::StartedBy;
use crate::run::{CapsuleDebug, DebuggedHere};

#[cfg(feature = "scenario")]
gpui::actions!(debug, [ScenarioTakeOver, ScenarioGiveBack]);

/// For the scenarios only, until they have the buttons of the panel to click: this function, its
/// call below and the two actions go together.
#[cfg(feature = "scenario")]
fn scenario_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(cx.listener(|this, _: &ScenarioTakeOver, _, cx| this.take_over_debugging(cx)))
        .on_action(cx.listener(|this, _: &ScenarioGiveBack, _, cx| this.give_back_debugging(cx)))
}

pub(super) fn debug_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    #[cfg(feature = "scenario")]
    let root = scenario_actions(root, cx);
    let root = root
        .on_action(cx.listener(|this, _: &keys::TogglePanel, window, cx| {
            this.toggle_debug_panel(window, cx)
        }))
        .on_action(cx.listener(|this, _: &keys::SwitchPanel, window, cx| {
            match this.debug_panel_shown() {
                true => this.hide_debug_panel(window, cx),
                false => this.show_debug_panel(window, cx),
            }
        }))
        .on_action(cx.listener(|this, _: &keys::DebugActive, window, cx| {
            this.debug_active_config(window, cx)
        }))
        .on_action(
            cx.listener(|this, _: &keys::DebugAtCaret, window, cx| this.debug_at_caret(window, cx)),
        )
        .on_action(
            cx.listener(|this, _: &keys::DebugMark, window, cx| this.debug_clicked(window, cx)),
        )
        .on_action(cx.listener(|this, _: &keys::RunToCaret, _, cx| this.run_to_caret(cx)));
    // Without a session the keys are whoever's they were.
    root.on_action(cx.listener(|this, _: &keys::Continue, _, cx| {
        this.tell_debugger(cx, |debugger, _| debugger.go_on())
    }))
    .on_action(cx.listener(|this, _: &keys::Pause, _, cx| {
        this.tell_debugger(cx, |debugger, _| debugger.pause())
    }))
    .on_action(cx.listener(|this, _: &keys::StepOver, _, cx| {
        this.tell_debugger(cx, |debugger, _| debugger.step(Step::Over))
    }))
    .on_action(cx.listener(|this, _: &keys::StepInto, _, cx| {
        this.tell_debugger(cx, |debugger, _| debugger.step(Step::Into))
    }))
    .on_action(cx.listener(|this, _: &keys::StepOut, _, cx| {
        this.tell_debugger(cx, |debugger, _| debugger.step(Step::Out))
    }))
    .on_action(cx.listener(|this, _: &keys::Stop, _, cx| {
        this.tell_debugger(cx, |debugger, cx| debugger.close(cx))
    }))
    .on_action(cx.listener(|this, _: &keys::Restart, _, cx| {
        let known = this.debug.debugger.read(cx).session().is_some();
        match known {
            true => this
                .debug
                .debugger
                .update(cx, |debugger, cx| debugger.restart(cx)),
            false => cx.propagate(),
        }
    }))
}

impl Workspace {
    fn tell_debugger(
        &mut self,
        cx: &mut Context<Self>,
        what: impl FnOnce(&mut Debugger, &mut Context<Debugger>),
    ) {
        if !self.debug.debugger.read(cx).is_live() {
            return cx.propagate();
        }
        self.debug.debugger.update(cx, what);
    }

    pub(super) fn on_debugger_event(
        &mut self,
        event: &DebuggerEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // What an agent does with the program doesn't disturb the user at their work.
        let session = self.debug.debugger.read(cx).session();
        let background =
            session.is_some_and(|session| session.agent().is_some() && !session.is_taken());
        match event {
            DebuggerEvent::KeptChanged => self.schedule_state_save(cx),
            DebuggerEvent::Started => {
                self.debug.real_paths.clear();
                if !background {
                    self.show_debug_panel(window, cx)
                }
            }
            DebuggerEvent::Stood { .. } if background => self.follow_execution(cx),
            DebuggerEvent::Stood { aside, followed } => {
                match !followed && self.is_busy_elsewhere(window, cx) {
                    true => self.follow_execution(cx),
                    false => self.go_to_execution(false, window, cx),
                }
                if !aside {
                    come_in_front(window, cx);
                }
            }
            DebuggerEvent::Looked => self.go_to_execution(false, window, cx),
            DebuggerEvent::Moved | DebuggerEvent::Ended => self.follow_execution(cx),
            DebuggerEvent::Printed => {}
            DebuggerEvent::Closed => self.close_debug_panel(window, cx),
            DebuggerEvent::Again(request, by) => {
                let mut request = request.as_ref().clone();
                // It may have been corrected since.
                if let Some(now) = self.run.toolbar.as_it_is_now(&request.config) {
                    request.config = now.clone();
                }
                self.start_debugging(request, *by, cx);
            }
        }
    }

    pub(super) fn on_debug_panel_event(
        &mut self,
        event: &DebugPanelEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            DebugPanelEvent::FocusEditor => self.focus_active(window, cx),
            DebugPanelEvent::Hide => self.hide_debug_panel(window, cx),
            DebugPanelEvent::OpenCode => {
                self.focus_active(window, cx);
                self.go_to_execution(true, window, cx);
            }
            DebugPanelEvent::Open(place) => {
                let location = Location {
                    path: place.path.clone(),
                    line: place.line,
                    start: 0,
                    end: 0,
                };
                self.open_location(location, true, window, cx);
            }
            DebugPanelEvent::OpenLink(link) => self.open_terminal_link(link, window, cx),
            DebugPanelEvent::Configure(config) => {
                let now = self.run.toolbar.as_it_is_now(config);
                let edited = now.unwrap_or(config).clone();
                self.open_run_config_modal(Some(edited), window, cx)
            }
            DebugPanelEvent::OpenSettings => self.open_debug_settings(window, cx),
            DebugPanelEvent::OpenChat(chat) => self.show_claude_session(*chat, window, cx),
            DebugPanelEvent::TakeOver => self.take_over_debugging(cx),
            DebugPanelEvent::GiveBack => self.give_back_debugging(cx),
        }
    }

    /// `.flux/debug.toml` as it is, or a new one to fill in.
    fn open_debug_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(file) = self.root.as_ref().map(|it| it.join(DEBUG_CONFIG_REL_PATH)) else {
            return;
        };
        let made = cx.background_spawn({
            let file = file.clone();
            async move {
                if file.exists() {
                    return Ok(());
                }
                let folder = file.parent().unwrap_or(&file);
                std::fs::create_dir_all(folder)?;
                std::fs::write(&file, NEW_SETTINGS)
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let made = made.await;
            this.update_in(cx, |this, window, cx| match made {
                Ok(()) => this.open_file(file, true, window, cx),
                Err(error) => this.show_message(error.to_string().into(), cx),
            })
            .ok();
        })
        .detach();
    }

    // --- The start and the end ---

    /// Debugs `config`, of its tests only `tests`. What is debugged already ends first: by itself
    /// when it is the same, after a question when it is something else.
    pub(super) fn debug_config(
        &mut self,
        config: RunConfig,
        tests: Vec<TestId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let request = DebugRequest {
            root,
            config,
            tests,
        };
        let debugger = self.debug.debugger.read(cx);
        let going = debugger.session().filter(|_| debugger.is_live());
        let other = going.filter(|session| !session.is_of(&request.config, &request.tests));
        let Some(other) = other else {
            return self.start_debugging(request, StartedBy::Person, cx);
        };
        let next = match request.tests.as_slice() {
            [test] => test.name().to_string(),
            _ => request.config.name.clone(),
        };
        let answer = Dialog::warning(tr("Stop the current debugging?"))
            .message(trf(
                "“{0}” is still being debugged. “{1}” will start.",
                &[&other.title(), &next],
            ))
            .primary(tr("Stop and Start"))
            .cancel(tr("Cancel"))
            .show(window, cx);
        cx.spawn(async move |this, cx| {
            if answer.await == Some(0) {
                this.update(cx, |this, cx| {
                    this.start_debugging(request, StartedBy::Person, cx)
                })
                .ok();
            }
        })
        .detach();
    }

    /// The files of the project are saved first: what runs reads them from the disk.
    pub(super) fn start_debugging(
        &mut self,
        request: DebugRequest,
        by: StartedBy,
        cx: &mut Context<Self>,
    ) {
        let saved = self.save_project_files(cx);
        self.debug
            .debugger
            .update(cx, |debugger, cx| debugger.start(request, by, saved, cx));
    }

    /// ⌃D and the bug of the title bar: the configuration chosen there.
    pub(super) fn debug_active_config(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(config) = self.run.toolbar.active_config().cloned() else {
            return self.open_run_config_modal(None, window, cx);
        };
        // The panel says why, when there is nothing to debug it with.
        self.debug_config(config, Vec::new(), window, cx);
    }

    /// ⌘F2 is for the debugging when it is what the user looks at, or when nothing else goes on.
    pub(super) fn stop_debugging_first(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.debug.debugger.read(cx).is_live() {
            return false;
        }
        let (seen, capsule) = (self.run_panel_shown(), self.run.toolbar.shown_run);
        let runs = self.run.panel.read(cx).tabs().to_stop(seen, capsule);
        if !self.debug_panel_shown() && runs.is_some() {
            return false;
        }
        self.debug
            .debugger
            .update(cx, |debugger, cx| debugger.close(cx));
        true
    }

    /// The name of what is debugged, for the question about running programs.
    pub(super) fn debugged_program(&self, cx: &App) -> Option<String> {
        let debugger = self.debug.debugger.read(cx);
        let session = debugger.session().filter(|_| debugger.is_live())?;
        Some(session.title().to_string())
    }

    // --- The title bar and the status bar ---

    /// What the capsule says of debugging: about the session while it is of the configuration
    /// there, otherwise whether that one can be debugged.
    pub(super) fn capsule_debug(&self, cx: &App) -> CapsuleDebug {
        let Some(config) = self.run.toolbar.displayed_config() else {
            return CapsuleDebug::Absent;
        };
        let debugger = self.debug.debugger.read(cx);
        let session =
            (debugger.session()).filter(|session| debugger.is_live() && session.is_of(config, &[]));
        match session {
            Some(session) => CapsuleDebug::Going(debugged_here(session)),
            None if debugger.adapter_for(config).is_some() => CapsuleDebug::Ready,
            None => CapsuleDebug::Absent,
        }
    }

    /// To the line the program stands at; while it runs, to the panel.
    pub(super) fn show_debugged(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.debug.shown.is_some() {
            true => {
                self.focus_active(window, cx);
                self.go_to_execution(true, window, cx)
            }
            false => self.show_debug_panel(window, cx),
        }
    }

    // --- The project ---

    /// Another project in the window: its debuggers and folder, what was debugged ends.
    pub(super) fn reset_debug(&mut self, cx: &mut Context<Self>) {
        let root = self.root.clone();
        self.debug
            .debugger
            .update(cx, |debugger, cx| debugger.set_root(root.clone(), cx));
        self.debug.panel.update(cx, |panel, _| panel.set_root(root));
    }

    /// The project's own debuggers may be others; `None` — anything may have changed.
    pub(super) fn debugger_files_changed(
        &mut self,
        paths: Option<&[PathBuf]>,
        cx: &mut Context<Self>,
    ) {
        self.debug.debugger.update(cx, |debugger, cx| {
            if debugger.changes_adapters(paths) {
                debugger.look_for_adapters(cx);
            }
        });
    }

    // --- The panel ---

    pub(super) fn debug_panel_shown(&self) -> bool {
        !self.covered() && self.bottom_tool() == Some(BottomTool::Debug)
    }

    /// ⌘5: shows the panel with the keyboard in it; from the panel, hides it.
    fn toggle_debug_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.debug_panel_shown() && self.debug.panel.read(cx).contains_focus(window, cx) {
            return self.hide_debug_panel(window, cx);
        }
        self.show_debug_panel(window, cx);
        self.debug
            .panel
            .update(cx, |panel, cx| panel.focus(window, cx));
    }

    /// The panel is in sight; the keyboard stays where it is.
    pub(super) fn show_debug_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.uncover(window, cx);
        self.open_bottom(BottomTool::Debug);
        cx.notify();
    }

    /// The session goes on without the panel; one that is over goes with it.
    fn hide_debug_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let debugger = self.debug.debugger.read(cx);
        if debugger.session().is_some() && !debugger.is_live() {
            self.debug
                .debugger
                .update(cx, |debugger, cx| debugger.close(cx));
        }
        self.close_debug_panel(window, cx);
    }

    fn close_debug_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.follow_execution(cx);
        let focused = self.debug.panel.read(cx).contains_focus(window, cx);
        self.debug.open = false;
        if focused || window.focused(cx).is_none() {
            self.focus_active(window, cx);
        }
        cx.notify();
    }
}

fn debugged_here(session: &Session) -> DebuggedHere {
    let stands = session.looks_standing();
    let line = session.stands_in().map(|place| place.line + 1);
    let words = match (session.status(), line) {
        (DebugStatus::Starting(StartStep::Building), _) => tr("Building…").into(),
        (DebugStatus::Starting(StartStep::Installing { .. }), _) => tr("Installing…").into(),
        (DebugStatus::Starting(StartStep::Connecting), _) => tr("Starting…").into(),
        (_, Some(line)) if stands => trf("Paused {0}", &[&line]),
        _ if stands => tr("Paused").into(),
        _ => tr("Executing").into(),
    };
    DebuggedHere {
        words,
        about: format!("{} · {}", session.adapter_name(), session.words()),
        stands,
        launched: !matches!(session.status(), DebugStatus::Starting(_)),
        attached: session.is_attached(),
    }
}

/// What `.flux/debug.toml` begins with when there is none.
const NEW_SETTINGS: &str = "# Debuggers of this project, in addition to those Flux knows.\n\n";

/// The program has stopped while the user is in another application: Flux comes in front. Never in a
/// scenario: its windows aren't for the user.
fn come_in_front(window: &mut Window, cx: &mut App) {
    if std::env::var_os("FLUX_SCENARIO").is_none() && cx.active_window().is_none() {
        cx.activate(true);
        window.activate_window();
    }
}

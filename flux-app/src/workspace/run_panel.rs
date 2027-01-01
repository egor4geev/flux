//! The run panel in the window: what is run goes there, and what it asks for is done here.

use std::path::PathBuf;

use gpui::prelude::*;
use gpui::{App, Context, Div, SharedString, Task, Window};

use super::Workspace;
use super::islands::BottomTool;
use super::structs::run_tool::RunTool;
use crate::base::components as ui;
use crate::run::RunPanel;
use crate::run::actions::{SwitchPanel, TogglePanel};
use crate::run::api::{RunPanelEvent, RunRequest};

pub(super) fn run_panel_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(
        cx.listener(|this, _: &TogglePanel, window, cx| this.toggle_run_panel(window, cx)),
    )
    .on_action(cx.listener(|this, _: &SwitchPanel, window, cx| this.switch_run_panel(window, cx)))
}

impl Workspace {
    /// Running in a new window: the panel redraws it, and the capsule and the marks show its runs.
    pub(super) fn build_run(
        root: Option<PathBuf>,
        height: &ui::BottomIslandHeight,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> RunTool {
        let panel = cx.new(|cx| RunPanel::new(root.clone(), height.clone(), cx));
        cx.observe(&panel, |this, panel, cx| {
            this.run.toolbar.follow(panel.read(cx).tabs());
            this.publish_live_runs(cx);
            cx.notify();
        })
        .detach();
        cx.subscribe_in(&panel, window, |this, _, event, window, cx| {
            this.on_run_panel_event(event, window, cx)
        })
        .detach();
        RunTool {
            toolbar: Default::default(),
            marks: Self::build_run_marks(root, &panel, window, cx),
            panel,
            open: false,
            clicked: None,
            quiet_chat: None,
            agents: None,
        }
    }

    /// Another project in the window: what ran in the old one ends, and its code is run in another
    /// way.
    pub(super) fn reset_runs(&mut self, cx: &mut Context<Self>) {
        let root = self.root.clone();
        self.run
            .panel
            .update(cx, |panel, cx| panel.set_root(root.clone(), cx));
        self.run
            .marks
            .update(cx, |marks, cx| marks.set_root(root, cx));
        self.reload_run_configs(cx);
    }

    fn on_run_panel_event(
        &mut self,
        event: &RunPanelEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            RunPanelEvent::Run(request) => self.start_run(request.as_ref().clone(), window, cx),
            RunPanelEvent::Debug(config, test) => {
                self.debug_config(config.as_ref().clone(), vec![test.clone()], window, cx)
            }
            RunPanelEvent::OpenLink(link) => self.open_terminal_link(link, window, cx),
            RunPanelEvent::TestsChanged => cx.notify(),
            RunPanelEvent::Configure(config) => {
                self.open_run_config_modal(Some(config.as_ref().clone()), window, cx)
            }
            RunPanelEvent::AskAgent => self.watch_test_target(window, cx),
            RunPanelEvent::SendToAgent(message) => self.send_failed_test(message, window, cx),
            RunPanelEvent::OpenChat(session) => self.show_claude_session(*session, window, cx),
            RunPanelEvent::Say(text) => self.show_message(text.clone().into(), cx),
            RunPanelEvent::FocusEditor => self.focus_active(window, cx),
            RunPanelEvent::Hide => self.hide_run_panel(window, cx),
        }
    }

    /// Runs `request` in the panel, which shows; the keyboard stays where it is.
    pub(super) fn run_request(
        &mut self,
        request: RunRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.uncover(window, cx);
        self.open_bottom(BottomTool::Run);
        self.start_run(request, window, cx);
        cx.notify();
    }

    /// The files of the project are saved first: what runs reads them from the disk.
    fn start_run(&mut self, request: RunRequest, window: &mut Window, cx: &mut Context<Self>) {
        let saved = self.save_project_files(cx);
        self.run
            .panel
            .update(cx, |panel, cx| panel.start(request, saved, window, cx));
    }

    /// Writes the changed documents of the project to the disk.
    pub(super) fn save_project_files(&self, cx: &mut Context<Self>) -> Task<()> {
        let changed = self.editors(cx).into_iter().filter(|editor| {
            let document = editor.read(cx).document();
            let inside = |path: &std::path::Path| {
                self.root
                    .as_ref()
                    .is_some_and(|root| path.starts_with(root))
            };
            document.is_modified() && document.path().is_some_and(inside)
        });
        let changed: Vec<_> = changed.collect();
        let saving: Vec<Task<bool>> = changed
            .iter()
            .map(|editor| editor.update(cx, |editor, cx| editor.save(cx)))
            .collect();
        cx.spawn(async move |_, _| {
            for file in saving {
                file.await;
            }
        })
    }

    pub(super) fn run_panel_shown(&self) -> bool {
        !self.covered() && self.bottom_tool() == Some(BottomTool::Run)
    }

    /// ⌘4: shows the panel with the keyboard in it; from the panel, hides it.
    fn toggle_run_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.run_panel_shown() && self.run.panel.read(cx).contains_focus(window, cx) {
            return self.hide_run_panel(window, cx);
        }
        self.show_run_panel(window, cx);
        self.run
            .panel
            .update(cx, |panel, cx| panel.focus(window, cx));
    }

    /// The button on the strip: the panel shows or hides, whatever has the keyboard.
    fn switch_run_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.run_panel_shown() {
            true => self.hide_run_panel(window, cx),
            false => self.show_run_panel(window, cx),
        }
    }

    pub(super) fn show_run_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.uncover(window, cx);
        self.open_bottom(BottomTool::Run);
        cx.notify();
    }

    fn hide_run_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let focused = self.run.panel.read(cx).contains_focus(window, cx);
        self.run.open = false;
        if focused || window.focused(cx).is_none() {
            self.focus_active(window, cx);
        }
        cx.notify();
    }

    /// The programs of the run panel with their processes, for the memory report.
    pub(crate) fn run_programs(&self, cx: &App) -> Vec<(SharedString, u32)> {
        self.run.panel.read(cx).processes(cx)
    }
}

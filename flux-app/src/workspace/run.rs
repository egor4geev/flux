//! The Run toolbar in the window: its actions, the configurations of the project, the popover, the
//! configuration editor. What runs is in the run panel (`run_panel.rs`).

use std::rc::Rc;

use flux_run::RunConfig;
use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Div, Entity, Window};

use super::Workspace;
use crate::base::components as ui;
use crate::debug::Debugger;
use crate::debug::actions::{Continue, DebugActive};
use crate::i18n::tr;
use crate::run::api::RunRequest;
use crate::run::{
    OpenConfigModal, OpenConfigPopover, ReloadConfigs, RestartActive, RunActionCallback, RunActive,
    RunCapsuleCallbacks, RunConfigModal, RunConfigModalEvent, RunPopover, RunPopoverEvent,
    StopActive, capsule_anchor, render_run_capsule,
};

/// A button of the capsule: what it does in the window.
fn tells(
    cx: &Context<Workspace>,
    what: fn(&mut Workspace, &mut Window, &mut Context<Workspace>),
) -> RunActionCallback {
    let workspace = cx.weak_entity();
    Rc::new(move |window, cx| {
        workspace.update(cx, |ws, cx| what(ws, window, cx)).ok();
    })
}

/// A button of the capsule about the program being debugged.
fn tells_debugger(
    cx: &Context<Workspace>,
    what: fn(&mut Debugger, &mut Context<Debugger>),
) -> RunActionCallback {
    let workspace = cx.weak_entity();
    Rc::new(move |_, cx| {
        workspace
            .update(cx, |ws, cx| ws.debug.debugger.update(cx, what))
            .ok();
    })
}

impl Workspace {
    /// Registers Run toolbar actions on the workspace root element.
    pub(super) fn run_actions(&self, root: Div, cx: &mut Context<Self>) -> Div {
        root.on_action(
            cx.listener(|this, _: &RunActive, window, cx| this.run_active_config(window, cx)),
        )
        .on_action(cx.listener(|this, _: &StopActive, _, cx| this.stop_active_run(cx)))
        .on_action(
            cx.listener(|this, _: &RestartActive, window, cx| this.restart_active_run(window, cx)),
        )
        .on_action(
            cx.listener(|this, _: &OpenConfigPopover, window, cx| {
                this.open_run_popover(window, cx)
            }),
        )
        .on_action(cx.listener(|this, _: &OpenConfigModal, window, cx| {
            this.open_run_config_modal(None, window, cx)
        }))
        .on_action(cx.listener(|this, _: &ReloadConfigs, _, cx| this.reload_run_configs(cx)))
    }

    /// Reads `.flux/run.toml` and looks for the targets of the current project again, off the UI
    /// thread; a newer request takes the place of one that hasn't ended.
    pub(super) fn reload_run_configs(&mut self, cx: &mut Context<Self>) {
        let root = self.root.clone();
        let loading = cx.background_spawn(async move {
            root.map(|root| flux_run::load_all(&root))
                .unwrap_or_default()
        });
        self.run.toolbar.loading = Some(cx.spawn(async move |this, cx| {
            let configs = loading.await;
            this.update(cx, |this, cx| this.set_run_configs(configs, None, cx))
                .ok();
        }));
    }

    fn set_run_configs(
        &mut self,
        configs: Vec<RunConfig>,
        selected: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.run
            .panel
            .update(cx, |panel, cx| panel.set_configs(&configs, cx));
        self.run.toolbar.apply_configs(configs, selected);
        self.run.toolbar.follow(self.run.panel.read(cx).tabs());
        cx.notify();
    }

    /// The configuration the capsule shows from now on.
    fn select_run_config(&mut self, id: &str, cx: &mut Context<Self>) {
        self.run.toolbar.select(id);
        self.run.toolbar.follow(self.run.panel.read(cx).tabs());
        cx.notify();
    }

    /// Renders the title bar Run capsule when a project is open.
    pub(super) fn render_run_capsule(
        &self,
        name_max: f32,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        self.root.as_ref()?;
        let ws_open = cx.weak_entity();
        let callbacks = RunCapsuleCallbacks {
            is_popover_open: Rc::new(move |cx| {
                ws_open
                    .upgrade()
                    .is_some_and(|ws| ws.read(cx).modal_is::<RunPopover>())
            }),
            on_toggle_popover: tells(cx, |ws, window, cx| ws.open_run_popover(window, cx)),
            on_run: tells(cx, |ws, window, cx| ws.run_active_config(window, cx)),
            on_stop: tells(cx, |ws, _, cx| ws.stop_shown_run(cx)),
            on_restart: tells(cx, |ws, window, cx| ws.restart_active_run(window, cx)),
            on_open_modal: tells(cx, |ws, window, cx| {
                ws.open_run_config_modal(None, window, cx)
            }),
            on_open_output: tells(cx, |ws, window, cx| ws.show_run_output(window, cx)),
            on_debug: tells(cx, |ws, window, cx| ws.debug_active_config(window, cx)),
            debug_keys: ui::shortcut_for(&DebugActive, cx),
            on_show_debug: tells(cx, |ws, window, cx| ws.show_debugged(window, cx)),
            on_continue_debug: tells_debugger(cx, |debugger, _| debugger.go_on()),
            continue_keys: ui::shortcut_for(&Continue, cx),
            on_restart_debug: tells_debugger(cx, |debugger, cx| debugger.restart(cx)),
            on_stop_debug: tells_debugger(cx, |debugger, cx| debugger.close(cx)),
        };
        Some(render_run_capsule(
            &self.run.toolbar,
            &self.capsule_debug(cx),
            name_max,
            callbacks,
            cx,
        ))
    }

    /// Runs the configuration chosen in the capsule; without any, the editor of configurations
    /// opens.
    pub(super) fn run_active_config(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.run.toolbar.active_config().cloned() {
            Some(config) => self.run_request(RunRequest::configuration(config), window, cx),
            None => self.open_run_config_modal(None, window, cx),
        }
    }

    /// ⌘F2: stops what is in sight — the run in front of the panel, or the one the capsule shows;
    /// without them, what a mark in the code started. Its output stays in the panel.
    fn stop_active_run(&mut self, cx: &mut Context<Self>) {
        if self.stop_debugging_first(cx) {
            return;
        }
        let (seen, capsule) = (self.run_panel_shown(), self.run.toolbar.shown_run);
        self.run.panel.update(cx, |panel, cx| {
            if let Some(run) = panel.tabs().to_stop(seen, capsule) {
                panel.stop(run, cx);
            }
        });
    }

    /// Stop in the capsule: the run it shows.
    fn stop_shown_run(&mut self, cx: &mut Context<Self>) {
        if let Some(run) = self.run.toolbar.shown_run {
            self.run.panel.update(cx, |panel, cx| panel.stop(run, cx));
        }
    }

    /// Runs once more what the capsule shows: after it has ended, if it still goes on.
    fn restart_active_run(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.run.toolbar.displayed_config().cloned() {
            Some(config) => self.run_request(RunRequest::configuration(config), window, cx),
            None => self.open_run_config_modal(None, window, cx),
        }
    }

    /// The run of the capsule comes in front in the panel.
    fn show_run_output(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(run) = self.run.toolbar.shown_run {
            self.run
                .panel
                .update(cx, |panel, cx| panel.activate(run, cx));
        }
        self.show_run_panel(window, cx);
    }

    /// Opens or closes the anchored Run target selector popover.
    pub(super) fn open_run_popover(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let configs = self.run.toolbar.configs.clone();
        let active_id = self.run.toolbar.active_config().map(|cfg| cfg.id.clone());
        let mut anchor = capsule_anchor(window);
        anchor.x = anchor.x.min(window.viewport_size().width - gpui::px(8.));
        anchor.y = anchor
            .y
            .max(gpui::px(crate::base::components::TITLE_BAR_HEIGHT + 2.));
        self.toggle_modal(window, cx, move |_, cx| {
            RunPopover::new(configs, active_id, cx)
        });
        self.anchor_modal_at(anchor, gpui::Corner::TopRight);
        if let Some(popover) = self.modal_view::<RunPopover>() {
            cx.subscribe_in(
                &popover,
                window,
                |this, _, event: &RunPopoverEvent, window, cx| match event {
                    RunPopoverEvent::Select(id) => this.select_run_config(id, cx),
                    RunPopoverEvent::QuickRun(id) => {
                        this.select_run_config(id, cx);
                        this.run_active_config(window, cx);
                    }
                    RunPopoverEvent::Edit(id) => {
                        let configs = &this.run.toolbar.configs;
                        let config = configs.iter().find(|config| config.id == *id).cloned();
                        let ws = cx.weak_entity();
                        window.defer(cx, move |window, cx| {
                            ws.update(cx, |ws, cx| ws.open_run_config_modal(config, window, cx))
                                .ok();
                        });
                    }
                    RunPopoverEvent::OpenModal => {
                        let ws = cx.weak_entity();
                        window.defer(cx, move |window, cx| {
                            ws.update(cx, |ws, cx| ws.open_run_config_modal(None, window, cx))
                                .ok();
                        });
                    }
                },
            )
            .detach();
        }
    }

    /// Opens the `.flux/run.toml` configuration editor modal (reads directly from disk) with
    /// `edited`, or the configuration in the toolbar. Asked for once more, it closes.
    pub(super) fn open_run_config_modal(
        &mut self,
        edited: Option<RunConfig>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self.root.clone() else {
            self.show_message(
                tr("Open a project first to configure run targets").into(),
                cx,
            );
            return;
        };
        if self.configs_stay(window, cx) {
            return;
        }
        let edited = edited.or_else(|| self.run.toolbar.active_config().cloned());
        self.toggle_dialog(window, cx, move |_, cx| {
            RunConfigModal::new(root, edited, cx)
        });
        if let Some(modal) = self.modal_view::<RunConfigModal>() {
            cx.subscribe(&modal, |this, _, event: &RunConfigModalEvent, cx| {
                let RunConfigModalEvent::Saved(saved) = event;
                // What the tabs ran is what the file says now, before the capsule looks for its run.
                this.run
                    .panel
                    .update(cx, |panel, cx| panel.configs_saved(&saved.moved, cx));
                this.debug
                    .debugger
                    .update(cx, |debugger, cx| debugger.configs_saved(&saved.moved, cx));
                this.set_run_configs(saved.configs.clone(), saved.selected_id.clone(), cx)
            })
            .detach();
        }
    }

    /// The window with the configurations, with changes nobody has saved.
    pub(super) fn unsaved_configs(&self, cx: &App) -> Option<Entity<RunConfigModal>> {
        let modal = self.modal_view::<RunConfigModal>()?;
        modal.read(cx).has_unsaved().then_some(modal)
    }

    /// The open window with the configurations has changes: it asks, and what was to come instead of
    /// it doesn't.
    pub(super) fn configs_stay(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(modal) = self.unsaved_configs(cx) else {
            return false;
        };
        modal.update(cx, |modal, cx| modal.close(window, cx));
        true
    }
}

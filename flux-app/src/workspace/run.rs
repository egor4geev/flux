//! Workspace integration for the Run toolbar: launching targets in `TerminalPanel`, handling
//! safe `pre_launch` chaining, stop/restart lifecycle, manual terminal close detection, telemetry,
//! popover, and config modal.

use std::rc::Rc;
use std::time::{Duration, Instant};

use flux_base::telemetry::{self, Metric};
use flux_run::{RunConfig, RunKind, RunSpec, RunState};
use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, Entity, SharedString, Window};

use super::Workspace;
use super::islands::BottomTool;
use crate::base::notification_center::NotificationGroup;
use crate::base::notifications::Notification;
use crate::i18n::{tr, trf};
use crate::run::{
    OpenConfigModal, OpenConfigPopover, ReloadConfigs, RestartActive, RunActive,
    RunCapsuleCallbacks, RunConfigModal, RunConfigModalEvent, RunPopover, RunPopoverEvent,
    StopActive, capsule_anchor, render_run_capsule,
};
use crate::terminal::api::{SpawnSpec, TerminalViewEvent};
use crate::terminal::{TerminalGroup, TerminalView};

const TIMER_TICK: Duration = Duration::from_secs(1);

impl Workspace {
    /// Registers Run toolbar actions on the workspace root element.
    pub(super) fn run_actions(&self, root: Div, cx: &mut Context<Self>) -> Div {
        root.on_action(
            cx.listener(|this, _: &RunActive, window, cx| this.run_active_config(window, cx)),
        )
        .on_action(cx.listener(|this, _: &StopActive, window, cx| this.stop_active_run(window, cx)))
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

    /// Reloads `.flux/run.toml` and auto-detected targets for the current project root.
    pub(super) fn reload_run_configs(&mut self, cx: &mut Context<Self>) {
        self.run.reload(self.root.as_deref());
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
        let ws_toggle = cx.weak_entity();
        let ws_run = cx.weak_entity();
        let ws_stop = cx.weak_entity();
        let ws_restart = cx.weak_entity();
        let ws_modal = cx.weak_entity();
        let ws_output = cx.weak_entity();
        let callbacks = RunCapsuleCallbacks {
            is_popover_open: Rc::new(move |cx| {
                ws_open
                    .upgrade()
                    .is_some_and(|ws| ws.read(cx).modal_is::<RunPopover>())
            }),
            on_toggle_popover: Rc::new(move |window, cx| {
                ws_toggle
                    .update(cx, |ws, cx| ws.open_run_popover(window, cx))
                    .ok();
            }),
            on_run: Rc::new(move |window, cx| {
                ws_run
                    .update(cx, |ws, cx| ws.run_active_config(window, cx))
                    .ok();
            }),
            on_stop: Rc::new(move |window, cx| {
                ws_stop
                    .update(cx, |ws, cx| ws.stop_active_run(window, cx))
                    .ok();
            }),
            on_restart: Rc::new(move |window, cx| {
                ws_restart
                    .update(cx, |ws, cx| ws.restart_active_run(window, cx))
                    .ok();
            }),
            on_open_modal: Rc::new(move |window, cx| {
                ws_modal
                    .update(cx, |ws, cx| ws.open_run_config_modal(None, window, cx))
                    .ok();
            }),
            on_open_output: Rc::new(move |window, cx| {
                ws_output
                    .update(cx, |ws, cx| ws.show_run_output(window, cx))
                    .ok();
            }),
        };
        Some(render_run_capsule(&self.run, name_max, callbacks, cx))
    }

    /// Launches the currently selected run configuration in `TerminalPanel`.
    pub(super) fn run_active_config(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(config) = self.run.active_config().cloned() else {
            return self.open_run_config_modal(None, window, cx);
        };
        self.launch_config(config, window, cx);
    }

    fn launch_config(&mut self, config: RunConfig, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else {
            return;
        };
        if self.run.is_active() {
            self.stop_active_run(window, cx);
        }
        let spec = match flux_run::resolve_spec(&config, &root) {
            Ok(spec) => spec,
            Err(err) => {
                let message = err.to_string();
                self.run.fail_for(Some(config), message.clone());
                self.notify(
                    Notification::error(tr("Cannot start run configuration"))
                        .body(message)
                        .group(NotificationGroup::Terminal),
                    cx,
                );
                return cx.notify();
            }
        };
        self.run.running_config = Some(config.clone());
        let title: SharedString = config.name.into();
        if let Some((pre_program, pre_args)) = spec.pre_launch.clone() {
            self.launch_pre_launch(spec, pre_program, pre_args, title, window, cx);
        } else {
            self.launch_main_terminal(spec, title, window, cx);
        }
    }

    /// Runs `pre_launch` safely via `terminal_command` (no shell string concatenation); on exit 0
    /// proceeds to the main command, on failure halts and keeps the build output tab open.
    fn launch_pre_launch(
        &mut self,
        spec: RunSpec,
        pre_program: String,
        pre_args: Vec<String>,
        title: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let command = match flux_run::terminal_command(&pre_program, &pre_args, &spec.cwd) {
            Ok(command) => command,
            Err(err) => return self.run_launch_failed(err.to_string(), cx),
        };
        let generation = self.run.next_generation();
        self.run.state = RunState::Building;
        self.run.pending_main = Some((spec.clone(), title.clone()));
        let build_title: SharedString = trf("{0} (build)", &[&title.as_ref()]).into();
        let spawn = SpawnSpec {
            keep_on_exit: true,
            command: Some(command),
            cwd: Some(spec.cwd),
            env: spec.env,
            title: Some(build_title),
            plugin: None,
        };
        let Some((group, view)) = self.spawn_run_terminal(spawn, window, cx) else {
            self.run.pending_main = None;
            return;
        };
        let weak_group = group.downgrade();
        let weak_view = view.downgrade();
        self.run.active_terminal = Some((weak_group.clone(), weak_view.clone()));
        self.watch_terminal_release(&view, generation, cx);
        self.run.terminal_subscription = Some(cx.subscribe_in(
            &view,
            window,
            move |this, _, event: &TerminalViewEvent, window, cx| {
                let TerminalViewEvent::ProcessEnded(code) = event else {
                    return;
                };
                if this.run.generation != generation {
                    return;
                }
                if *code == Some(0) {
                    let pending = this.run.pending_main.take();
                    if let (Some(group), Some(view)) = (weak_group.upgrade(), weak_view.upgrade()) {
                        group.update(cx, |group, cx| group.close_view(&view, window, cx));
                    }
                    if let Some((main_spec, main_title)) = pending {
                        this.launch_main_terminal(main_spec, main_title, window, cx);
                    }
                } else {
                    this.run.finish_with_exit(*code);
                    cx.notify();
                }
            },
        ));
        cx.notify();
    }

    fn launch_main_terminal(
        &mut self,
        spec: RunSpec,
        title: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let command = match flux_run::terminal_command(&spec.program, &spec.args, &spec.cwd) {
            Ok(command) => command,
            Err(err) => return self.run_launch_failed(err.to_string(), cx),
        };
        let generation = self.run.next_generation();
        let spawn = SpawnSpec {
            keep_on_exit: true,
            command: Some(command),
            cwd: Some(spec.cwd),
            env: spec.env,
            title: Some(title),
            plugin: None,
        };
        let Some((group, view)) = self.spawn_run_terminal(spawn, window, cx) else {
            return;
        };
        if let Some(config) = &self.run.running_config {
            telemetry::record(if config.kind == RunKind::Test {
                Metric::TestRunHuman
            } else {
                Metric::RunLaunchHuman
            });
            telemetry::record_milestone(Metric::FirstRunOrDebug);
        }
        self.run.state = RunState::Running;
        self.run.started_at = Some(Instant::now());
        self.run.active_terminal = Some((group.downgrade(), view.downgrade()));
        self.watch_terminal_release(&view, generation, cx);
        self.run.terminal_subscription = Some(cx.subscribe(
            &view,
            move |this, _, event: &TerminalViewEvent, cx| {
                let TerminalViewEvent::ProcessEnded(code) = event else {
                    return;
                };
                if this.run.generation != generation {
                    return;
                }
                this.run.finish_with_exit(*code);
                cx.notify();
            },
        ));
        self.start_run_timer(generation, cx);
        cx.notify();
    }

    /// Resets the Run capsule to `Idle` if the user manually closes the terminal tab while the
    /// target is still `Building` or `Running`.
    fn watch_terminal_release(
        &mut self,
        view: &Entity<TerminalView>,
        generation: u64,
        cx: &mut Context<Self>,
    ) {
        self.run.terminal_release_subscription =
            Some(cx.observe_release(view, move |this, _, cx| {
                if this.run.generation == generation && this.run.is_active() {
                    this.run.reset_to_idle();
                    cx.notify();
                }
            }));
    }

    fn run_launch_failed(&mut self, message: String, cx: &mut Context<Self>) {
        let failed = self.run.running_config.clone();
        self.run.fail_for(failed, message.clone());
        self.notify(
            Notification::error(tr("Cannot start run configuration"))
                .body(message)
                .group(NotificationGroup::Terminal),
            cx,
        );
        cx.notify();
    }

    fn spawn_run_terminal(
        &mut self,
        spec: SpawnSpec,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<(Entity<TerminalGroup>, Entity<TerminalView>)> {
        let group = match TerminalGroup::spawn_with(spec, self.root.clone(), window, cx) {
            Ok(group) => group,
            Err(err) => {
                self.run_launch_failed(err.to_string(), cx);
                return None;
            }
        };
        let view = group.read(cx).active_view();
        self.open_bottom(BottomTool::Terminal);
        self.terminal_panel.update(cx, |panel, cx| {
            panel.add_group(group.clone(), None, window, cx)
        });
        Some((group, view))
    }

    fn start_run_timer(&mut self, generation: u64, cx: &mut Context<Self>) {
        self.run.timer_task = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TIMER_TICK).await;
                let keep_going = this
                    .update(cx, |this, cx| {
                        let running = this.run.generation == generation
                            && matches!(this.run.state, RunState::Running);
                        if running {
                            cx.notify();
                        }
                        running
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        }));
    }

    /// Stops the active run process/tab cleanly and returns the capsule to `Idle`.
    pub(super) fn stop_active_run(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((group, view)) = self.run.active_terminal.take()
            && let (Some(group), Some(view)) = (group.upgrade(), view.upgrade())
        {
            group.update(cx, |group, cx| group.close_view(&view, window, cx));
        }
        self.run.reset_to_idle();
        cx.notify();
    }

    /// Stops the active run and launches the same running target (or the selected one if idle).
    pub(super) fn restart_active_run(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let target = self.run.restart_target();
        self.stop_active_run(window, cx);
        if let Some(config) = target {
            self.launch_config(config, window, cx);
        }
    }

    /// Reveals the terminal tab for the last run output.
    fn show_run_output(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((group, _)) = &self.run.active_terminal
            && let Some(group) = group.upgrade()
            && self.show_terminal_group(&group, true, window, cx)
        {
            return;
        }
        self.open_bottom(BottomTool::Terminal);
        cx.notify();
    }

    /// Opens or closes the anchored Run target selector popover.
    pub(super) fn open_run_popover(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let configs = self.run.configs.clone();
        let active_id = self.run.active_config().map(|cfg| cfg.id.clone());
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
                    RunPopoverEvent::Select(id) => {
                        this.run.select(id);
                        cx.notify();
                    }
                    RunPopoverEvent::QuickRun(id) => {
                        this.run.select(id);
                        this.run_active_config(window, cx);
                    }
                    RunPopoverEvent::Edit(id) => {
                        let id = id.clone();
                        let ws = cx.weak_entity();
                        window.defer(cx, move |window, cx| {
                            ws.update(cx, |ws, cx| ws.open_run_config_modal(Some(id), window, cx))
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

    /// Opens the `.flux/run.toml` configuration editor modal (reads directly from disk).
    pub(super) fn open_run_config_modal(
        &mut self,
        initial_id: Option<String>,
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
        let selected = initial_id.or_else(|| self.run.active_config().map(|cfg| cfg.id.clone()));
        self.toggle_dialog(window, cx, move |_, cx| {
            RunConfigModal::new(root, selected, cx)
        });
        if let Some(modal) = self.modal_view::<RunConfigModal>() {
            cx.subscribe(
                &modal,
                |this, _, event: &RunConfigModalEvent, cx| match event {
                    RunConfigModalEvent::Saved {
                        configs,
                        selected_id,
                    } => {
                        this.run.apply_configs(configs.clone(), selected_id.clone());
                        cx.notify();
                    }
                },
            )
            .detach();
        }
    }
}

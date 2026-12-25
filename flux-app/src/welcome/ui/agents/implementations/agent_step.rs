use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use flux_agent::{AgentDescriptor, AgentFactory};
use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, Div, Focusable as _, Hsla, Render, SharedString, Stateful,
    Window, div, px,
};

use crate::agents::{self, AgentRuntimeState, CliState};
use crate::base::components::{self as ui, NoticeKind};
use crate::base::icons::{self, IconName, icon};
use crate::base::params::{Line, card};
use crate::base::region_guard;
use crate::base::settings;
use crate::base::theme::{self, Theme, UiColors};
use crate::frame::settings_view;
use crate::i18n::{tr, trf};
use crate::terminal::TerminalView;
use crate::terminal::actions::ClosePane;
use crate::terminal::api::{SpawnSpec, TerminalLink, TerminalViewEvent};
use crate::welcome::ui::agents::{
    AgentStep, InlineTerminal, bind_keys, busy_dot, check_every_window,
};
use crate::welcome::ui::guide::{WelcomeGuide, by_tab, heading};

/// The terminal of a sign-in or an install, under the agents.
const TERMINAL_HEIGHT: f32 = 132.;

/// The square with an agent's mark.
const TILE: f32 = 30.;

/// How often and how long sign-in is polled while the terminal runs.
const SIGN_IN_POLL: Duration = Duration::from_secs(2);

const SIGN_IN_WAIT: Duration = Duration::from_secs(300);

impl AgentStep {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        bind_keys(cx);
        let mut subscriptions = vec![cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                this.check_all(cx);
            }
        })];
        if let Some(guard) = region_guard::global(cx) {
            subscriptions.push(cx.observe(&guard, |_, _, cx| cx.notify()));
        }
        let mut step = Self {
            states: HashMap::new(),
            answered: HashMap::new(),
            terminal: None,
            signing_in: false,
            terminal_done: false,
            _checks: HashMap::new(),
            _sign_in: None,
            _terminal_events: None,
            region_refusal: None,
            _subscriptions: subscriptions,
        };
        for factory in crate::base::agent_registry::all_factories(cx) {
            let id = factory.descriptor().id.as_str().to_string();
            let configured_path = settings::agent_config(&id, cx).path;
            if let Some(cached) = agents::cached_agent_state(&id, configured_path.as_deref()) {
                step.states.insert(id, cached);
            }
        }
        step.check_all(cx);
        step
    }

    fn check_all(&mut self, cx: &mut Context<Self>) {
        let factories = crate::base::agent_registry::all_factories(cx);
        for factory in factories {
            let id = factory.descriptor().id.as_str().to_string();
            self.check_agent(&id, cx);
        }
    }

    fn check_agent(&mut self, agent_id: &str, cx: &mut Context<Self>) {
        let Some(factory) = crate::base::agent_registry::factory(agent_id, cx) else {
            return;
        };
        let id = agent_id.to_string();
        let agent_settings = crate::base::agent_registry::agent_settings(&id, cx);
        let check =
            cx.background_spawn(async move { agents::probe_agent(&*factory, &agent_settings) });
        let id_update = id.clone();
        let task = cx.spawn(async move |this, cx| {
            let state = check.await;
            this.update(cx, |this, cx| this.set_state(&id_update, state, cx))
                .ok();
        });
        self._checks.insert(id, task);
    }

    fn set_state(&mut self, agent_id: &str, state: AgentRuntimeState, cx: &mut Context<Self>) {
        let ready = matches!(state.cli, CliState::Ready { .. });
        let was_answered = self
            .answered
            .insert(agent_id.to_string(), true)
            .unwrap_or(false);
        let was_ready = self
            .states
            .get(agent_id)
            .is_some_and(|s| matches!(s.cli, CliState::Ready { .. }));
        let news = ready && was_answered && !was_ready;
        if ready
            && self
                .terminal
                .as_ref()
                .is_some_and(|t| t.agent_id == agent_id)
        {
            self.signing_in = false;
            self.terminal_done = true;
            self._sign_in = None;
        }
        self.states.insert(agent_id.to_string(), state);
        cx.notify();
        if news {
            cx.defer(check_every_window);
        }
    }

    fn run_login(&mut self, agent_id: String, window: &mut Window, cx: &mut Context<Self>) {
        match region_guard::gate_for(&agent_id, true, cx) {
            region_guard::Gate::Go => self.region_refusal = None,
            region_guard::Gate::Wait => {
                let this = cx.weak_entity();
                let handle = window.window_handle();
                let aid = agent_id.clone();
                return region_guard::wait_for(&agent_id, cx, move |outcome, cx| {
                    handle
                        .update(cx, |_, window, cx| {
                            this.update(cx, |this, cx| match outcome {
                                Ok(()) => this.run_login(aid, window, cx),
                                Err(refusal) => {
                                    this.region_refusal = Some((aid, refusal));
                                    cx.notify();
                                }
                            })
                        })
                        .ok();
                });
            }
            region_guard::Gate::Refuse(refusal) => {
                self.region_refusal = Some((agent_id, refusal));
                return cx.notify();
            }
        }
        let Some(factory) = crate::base::agent_registry::factory(&agent_id, cx) else {
            return;
        };
        let agent_settings = crate::base::agent_registry::agent_settings(&agent_id, cx);
        let Some(cmd) = factory.login_command(&agent_settings) else {
            return self.check_agent(&agent_id, cx);
        };
        let cmd_line = agents::format_terminal_command(&cmd);
        let header = trf(
            "Sign in to {0} · {1}",
            &[&factory.descriptor().full_name, &cmd_line],
        );
        let spec = SpawnSpec {
            command: Some((cmd.program.to_string_lossy().into_owned(), cmd.args)),
            cwd: flux_platform::paths::home(),
            title: Some(cmd_line.into()),
            env: cmd.env,
            keep_on_exit: true,
            ..SpawnSpec::default()
        };
        self.spawn_inline_terminal(agent_id, header, spec, true, window, cx);
    }

    fn run_install(&mut self, agent_id: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(factory) = crate::base::agent_registry::factory(&agent_id, cx) else {
            return;
        };
        let Some(opt) = factory.descriptor().install_commands.first() else {
            return;
        };
        let header = trf(
            "Install {0} · {1}",
            &[&factory.descriptor().full_name, &opt.command],
        );
        let shell_cmd = if cfg!(windows) {
            (
                "cmd".to_string(),
                vec!["/C".to_string(), opt.command.clone()],
            )
        } else {
            (
                "/bin/sh".to_string(),
                vec!["-lc".to_string(), opt.command.clone()],
            )
        };
        let spec = SpawnSpec {
            command: Some(shell_cmd),
            cwd: flux_platform::paths::home(),
            title: Some(opt.command.clone().into()),
            keep_on_exit: true,
            ..SpawnSpec::default()
        };
        self.spawn_inline_terminal(agent_id, header, spec, false, window, cx);
    }

    fn spawn_inline_terminal(
        &mut self,
        agent_id: String,
        header: String,
        spec: SpawnSpec,
        watch_sign_in: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let terminal = match TerminalView::spawn_with(spec, None, window, cx) {
            Ok(terminal) => terminal,
            Err(error) => {
                self.states.insert(
                    agent_id,
                    AgentRuntimeState {
                        cli: CliState::Failed(error.to_string()),
                        ..AgentRuntimeState::default()
                    },
                );
                cx.notify();
                return;
            }
        };
        let aid_end = agent_id.clone();
        self._terminal_events = Some(cx.subscribe(
            &terminal,
            move |this, _, event, cx| match event {
                TerminalViewEvent::ProcessEnded(_) => {
                    this.signing_in = false;
                    this._sign_in = None;
                    this.check_agent(&aid_end, cx);
                }
                TerminalViewEvent::OpenLink(TerminalLink::Url(url)) => cx.open_url(url),
                _ => {}
            },
        ));
        window.focus(&terminal.read(cx).focus_handle(cx));
        self.terminal = Some(InlineTerminal {
            agent_id: agent_id.clone(),
            header,
            view: terminal,
        });
        self.signing_in = watch_sign_in;
        if watch_sign_in {
            self.watch_sign_in(agent_id, cx);
        }
        cx.notify();
    }

    fn close_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.terminal_done = false;
        let Some(terminal) = self.terminal.take() else {
            return;
        };
        self._terminal_events = None;
        self.signing_in = false;
        self._sign_in = None;
        if terminal
            .view
            .read(cx)
            .focus_handle(cx)
            .contains_focused(window, cx)
            && let Some(Some(guide)) = window.root::<WelcomeGuide>()
        {
            let handle = guide.read(cx).focus_handle(cx);
            window.focus(&handle);
        }
        cx.notify();
    }

    fn watch_sign_in(&mut self, agent_id: String, cx: &mut Context<Self>) {
        let Some(factory) = crate::base::agent_registry::factory(&agent_id, cx) else {
            return;
        };
        let agent_settings = crate::base::agent_registry::agent_settings(&agent_id, cx);
        self._sign_in = Some(cx.spawn(async move |this, cx| {
            let started = SystemTime::now();
            loop {
                cx.background_executor().timer(SIGN_IN_POLL).await;
                let factory = factory.clone();
                let agent_settings = agent_settings.clone();
                let state = cx
                    .background_spawn(
                        async move { agents::probe_agent(&*factory, &agent_settings) },
                    )
                    .await;
                let ready = matches!(state.cli, CliState::Ready { .. });
                let aid = agent_id.clone();
                if ready
                    && this
                        .update(cx, |this, cx| this.set_state(&aid, state, cx))
                        .is_err()
                {
                    break;
                }
                let timed_out = started.elapsed().map_or(true, |spent| spent > SIGN_IN_WAIT);
                if ready || timed_out {
                    break;
                }
            }
        }));
    }
}

// --- The look ---

/// What the row of an agent says about it: a word and its color.
fn state_of(cli: &CliState, stopped: bool, ui: UiColors) -> (&'static str, Hsla) {
    match cli {
        _ if stopped => (tr("Stopped by the country check"), ui.error),
        CliState::Ready { .. } => (tr("Agent connected"), ui.success),
        CliState::SignedOut { .. } => (tr("Sign in required"), ui.warning),
        CliState::Missing => (tr("Not installed"), ui.text_muted),
        CliState::Checking => (tr("Checking…"), ui.text_muted),
        CliState::NoGitBash => (tr("Needs Git for Windows"), ui.warning),
        CliState::Failed(_) => (tr("Doesn't respond"), ui.error),
    }
}

/// The line under the agent's name: its program and version, the account, the plan — or what to do.
fn detail(agent: &AgentDescriptor, runtime: &AgentRuntimeState) -> String {
    let program = &agent.cli_label;
    match &runtime.cli {
        CliState::Ready {
            version, account, ..
        } => {
            let account = account.clone();
            let account = account.unwrap_or_else(|| tr("Signed in").to_string());
            let mut parts = vec![format!("{program} {version}"), account];
            parts.extend(runtime.tier.clone());
            parts.join(" · ")
        }
        CliState::SignedOut { version, .. } => match version {
            Some(version) => format!("{program} {version} · {}", tr("not signed in")),
            None => format!("{program} · {}", tr("not signed in")),
        },
        CliState::Missing => tr("Install in terminal, then sign in").to_string(),
        // The agent's own words (English, technical) after the state in Flux's.
        CliState::Failed(error) => error.clone(),
        CliState::Checking | CliState::NoGitBash => program.clone(),
    }
}

impl AgentStep {
    /// How an agent is now; in a scenario — as its file with invented accounts says.
    fn state(&self, id: &str) -> AgentRuntimeState {
        #[cfg(feature = "scenario")]
        if let Some(state) = settings_view::invented_state(id) {
            return state;
        }
        self.states.get(id).cloned().unwrap_or_default()
    }

    fn render_agent(
        &self,
        factory: &Arc<dyn AgentFactory>,
        default_id: &str,
        cx: &mut Context<Self>,
    ) -> Line {
        let ui = Theme::ui(cx);
        let agent = factory.descriptor();
        let id = agent.id.as_str();
        let runtime = self.state(id);
        let stopped = region_guard::verdict_for(id, cx).blocks();
        let (label, color) = state_of(&runtime.cli, stopped, ui);
        let state = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(6.))
            .whitespace_nowrap()
            .text_size(px(theme::TEXT_SM))
            .text_color(color)
            .child(div().flex_none().size(px(6.)).rounded(px(3.)).bg(color))
            .child(label);
        let control = div()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(state)
            .children(self.render_action(agent, &runtime.cli, id == default_id, cx));
        Line::new(agent.full_name.clone())
            .tile(icons::agent_avatar_tile(agent, TILE, 18., 9., ui), TILE)
            .hint(SharedString::from(detail(agent, &runtime)))
            .control(control)
            .level()
    }

    /// What can be done with an agent the way it is now.
    fn render_action(
        &self,
        agent: &AgentDescriptor,
        cli: &CliState,
        is_default: bool,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let ui = Theme::ui(cx);
        let agent_id = agent.id.as_str().to_string();
        let button = |what: &str| SharedString::from(format!("welcome-{what}-{agent_id}"));
        let ready = |button: Stateful<Div>| Some(by_tab(button, ui).into_any_element());
        match cli {
            CliState::Ready { .. } if is_default => {
                Some(ui::tag(tr("Your default"), ui).into_any_element())
            }
            CliState::Ready { .. } => ready(
                ui::quiet_button(button("default"), tr("Make Default"), ui).on_click(cx.listener(
                    move |_, _: &ClickEvent, _, cx| {
                        let id = agent_id.clone();
                        settings::update_agents(cx, |agents| agents.default = Some(id));
                        cx.defer(check_every_window);
                        cx.notify();
                    },
                )),
            ),
            CliState::SignedOut { .. } => ready(
                ui::primary_button(button("sign-in"), tr("Sign in in terminal"), true, ui)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.run_login(agent_id.clone(), window, cx);
                    })),
            ),
            CliState::Missing if !agent.install_commands.is_empty() => ready(
                ui::text_button(button("install"), tr("Install in terminal"), false, ui).on_click(
                    cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.run_install(agent_id.clone(), window, cx);
                    }),
                ),
            ),
            CliState::Failed(_) | CliState::NoGitBash => ready(
                ui::text_button(button("retry"), tr("Check Again"), false, ui).on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.check_agent(&agent_id, cx);
                    }),
                ),
            ),
            CliState::Missing | CliState::Checking => None,
        }
    }

    /// The sign-in the country check has refused, and the way to try again.
    fn render_refusal(&self, cx: &mut Context<Self>) -> Option<Div> {
        let (agent_id, refusal) = self.region_refusal.as_ref()?;
        let ui = Theme::ui(cx);
        let agent_id = agent_id.clone();
        let again = ui::text_button("welcome-region-retry", tr("Check Again"), false, ui).on_click(
            cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.region_refusal = None;
                region_guard::check_again(cx);
                this.run_login(agent_id.clone(), window, cx);
            }),
        );
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .items_start()
            .gap_2()
            .child(refusal.reason())
            .child(by_tab(again, ui));
        Some(ui::notice_with(NoticeKind::Error, words, ui).mb(px(12.)))
    }

    /// How the buttons of Flux will read with the default agent; without any — where to connect one.
    fn render_names(&self, agent: &AgentDescriptor, cx: &mut Context<Self>) -> Option<Div> {
        let ui = Theme::ui(cx);
        let asking = |state: &CliState| matches!(state, CliState::Checking);
        let agents = crate::base::agent_registry::all_factories(cx);
        let states = agents
            .iter()
            .map(|agent| self.state(agent.descriptor().id.as_str()).cli);
        let states: Vec<CliState> = states.collect();
        let ready = |state: &CliState| matches!(state, CliState::Ready { .. });
        let row = div()
            .mt(px(14.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(7.))
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.text_muted);
        if !states.iter().any(ready) {
            // The answers are on their way: nothing to say yet.
            if states.iter().any(asking) {
                return None;
            }
            let again = ui::quiet_button("welcome-check-all", tr("Check Again"), ui)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.check_all(cx)));
            let words = tr("No agent connected yet. You can connect one later: Settings → Agents.");
            return Some(row.child(words).child(by_tab(again, ui)));
        }
        let names = [
            trf("Explain with {0}", &[&agent.name]),
            trf("Reply with {0}", &[&agent.name]),
            trf("Discuss task with {0}", &[&agent.name]),
        ];
        let row = row.child(tr("Interface buttons will show:"));
        Some(row.children(names.map(|name| ui::tag(name, ui))))
    }

    fn render_terminal(&self, terminal: &InlineTerminal, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        div()
            .flex()
            .flex_col()
            .rounded(px(ui::RADIUS_LG))
            .border_1()
            .border_color(ui.island_border)
            .bg(ui.input_background)
            .overflow_hidden()
            .child(
                div()
                    .h(px(32.))
                    .px_3()
                    .flex()
                    .items_center()
                    .gap_2()
                    .border_b_1()
                    .border_color(ui.divider)
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .child(icon(IconName::Terminal, ui.success).size(px(13.)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_family(theme::code_font())
                            .text_size(px(theme::TEXT_XS))
                            .child(terminal.header.clone()),
                    )
                    .when(self.signing_in, |header| {
                        header
                            .child(busy_dot("welcome-claude-signing-in", ui))
                            .child(tr("Waiting for the sign-in…"))
                    })
                    .child(
                        ui::icon_button("welcome-terminal-close", IconName::Close, ui).on_click(
                            cx.listener(|this, _, window, cx| this.close_terminal(window, cx)),
                        ),
                    ),
            )
            .child(div().h(px(TERMINAL_HEIGHT)).child(terminal.view.clone()))
    }
}

impl Render for AgentStep {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.terminal_done {
            cx.defer_in(window, |this, window, cx| this.close_terminal(window, cx));
        }
        let ui = Theme::ui(cx);
        let default = crate::base::agent_registry::default_factory(cx);
        let default = default.descriptor();
        let agents: Vec<Line> = settings_view::in_order(cx)
            .iter()
            .map(|factory| self.render_agent(factory, default.id.as_str(), cx))
            .collect();
        let terminal = self.terminal.as_ref();
        let terminal = terminal.map(|terminal| self.render_terminal(terminal, cx));
        div()
            .id("welcome-agents")
            .on_action(
                cx.listener(|this, _: &ClosePane, window, cx| this.close_terminal(window, cx)),
            )
            .child(heading(
                tr("Connect an agent for coding"),
                tr("Flux works with local coding agents by your subscription or key. You can connect several and switch between them."),
                ui,
            ))
            .children(self.render_refusal(cx))
            // A block: in a column the rows shrink to their text once one of them wraps.
            .child(card(agents, ui).block())
            .children(terminal.map(|terminal| terminal.mt(px(12.))))
            .children(self.render_names(default, cx))
    }
}

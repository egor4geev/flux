//! Agents setup (the welcome guide's fourth slide, mockups `02` / `02b`): probes every registered
//! coding agent (Google Gemini, Claude Code, …), lets the user sign in or install inside an inline
//! terminal, pick the default agent, and preview how Flux's interface buttons adapt to the chosen
//! agent's name.

use std::collections::HashMap;
use std::sync::Once;
use std::time::{Duration, SystemTime};

use flux_platform::paths::tilde;
use gpui::{
    Animation, AnimationExt as _, AnyElement, App, Context, Div, Entity, Focusable as _,
    FontWeight, KeyBinding, NoAction, Render, SharedString, Subscription, Task, Window,
    WindowHandle, div, prelude::*, px,
};

use super::guide::{CONTEXT, WelcomeGuide, heading};
use crate::agents::region_status;
use crate::agents::{self, AgentRuntimeState, CliState};
use crate::base::components::{self as ui, RADIUS_MD, RADIUS_SM};
use crate::base::icons::{self, IconName, icon};
use crate::base::region_guard::{self, Verdict};
use crate::base::settings;
use crate::base::theme::{self, Theme, UiColors};
use crate::frame::start_screen::shorten_path;
use crate::i18n::{tr, trf};
use crate::terminal::TerminalView;
use crate::terminal::actions::ClosePane;
use crate::terminal::api::{SpawnSpec, TerminalLink, TerminalViewEvent};
use crate::workspace::Workspace;

/// Height of the inline sign-in / install terminal drawn full-width below the agent cards.
const TERMINAL_HEIGHT: f32 = 152.;
/// Executable path max chars in card fact rows.
const PATH_CHARS: usize = 24;
/// How often and how long sign-in is polled while the terminal runs.
const SIGN_IN_POLL: Duration = Duration::from_secs(2);
const SIGN_IN_WAIT: Duration = Duration::from_secs(300);

pub struct ClaudeStep {
    /// Probed runtime state per registered agent ID.
    states: HashMap<String, AgentRuntimeState>,
    /// Agents that have answered at least once (so a later Ready notifies open Flux windows).
    answered: HashMap<String, bool>,
    /// Active inline terminal for login or install, plus its title and target agent ID.
    terminal: Option<InlineTerminal>,
    /// Waiting for sign-in on `terminal_agent`.
    signing_in: bool,
    /// Sign-in completed: close the inline terminal on the next frame.
    terminal_done: bool,
    _checks: HashMap<String, Task<()>>,
    _sign_in: Option<Task<()>>,
    _terminal_events: Option<Subscription>,
    /// Per-agent region refusal shown when Sign In is blocked by Country Check.
    region_refusal: Option<(String, crate::base::region_guard::Refusal)>,
    _subscriptions: Vec<Subscription>,
}

struct InlineTerminal {
    agent_id: String,
    header: String,
    view: Entity<TerminalView>,
}

impl ClaudeStep {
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
        window.focus(&terminal.read(cx).focus_handle);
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
            .focus_handle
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

    fn render_agent_card(
        &self,
        factory: &std::sync::Arc<dyn flux_agent::AgentFactory>,
        default_id: &str,
        cx: &mut Context<Self>,
    ) -> Div {
        let ui = Theme::ui(cx);
        let desc = factory.descriptor();
        let id = desc.id.as_str().to_string();
        let runtime = self.states.get(&id).cloned().unwrap_or_default();
        let is_default = id == default_id;
        let is_ready = matches!(runtime.cli, CliState::Ready { .. });
        let verdict = region_guard::verdict_for(&id, cx);

        let (status_label, status_bg, status_fg) = match &runtime.cli {
            CliState::Ready { .. } => (tr("Ready"), UiColors::tint(ui.success, 0.16), ui.success),
            CliState::SignedOut { .. } => (
                tr("Sign in required"),
                UiColors::tint(ui.warning, 0.16),
                ui.warning,
            ),
            CliState::Missing => (
                tr("Not installed"),
                UiColors::tint(ui.foreground, 0.08),
                ui.text_muted,
            ),
            CliState::Checking => (tr("Checking…"), UiColors::tint(ui.foreground, 0.08), ui.dim),
            CliState::Failed(_) | CliState::NoGitBash => {
                (tr("Needs setup"), UiColors::tint(ui.error, 0.16), ui.error)
            }
        };

        let subtitle: Option<String> = match (&runtime.tier, &runtime.cli) {
            (Some(tier), CliState::Ready { .. }) => Some(tier.clone()),
            _ => None,
        };

        let (found_dot, found_text, path_text) = match &runtime.cli {
            CliState::Ready {
                executable,
                version,
                ..
            } => (
                ui.success,
                trf("Found: {0}", &[version]),
                shorten_path(&tilde(executable), PATH_CHARS),
            ),
            CliState::SignedOut {
                executable,
                version,
            } => (
                ui.success,
                match version {
                    Some(v) => trf("Found: {0}", &[v]),
                    None => tr("Installed").to_string(),
                },
                shorten_path(&tilde(executable), PATH_CHARS),
            ),
            CliState::Checking => (ui.dim, tr("Checking…").to_string(), String::new()),
            CliState::Missing => (ui.dim, tr("Not installed").to_string(), String::new()),
            CliState::NoGitBash => (
                ui.warning,
                tr("Needs Git for Windows").to_string(),
                String::new(),
            ),
            // Flux's words first; the agent's own (English, technical) on the second line.
            CliState::Failed(err) => (ui.error, tr("Doesn't respond").to_string(), err.clone()),
        };

        let (acct_dot, acct_text, acct_color) = match &runtime.cli {
            CliState::Ready { account, .. } => (
                ui.success,
                trf(
                    "Account: {0}",
                    &[&account
                        .clone()
                        .unwrap_or_else(|| tr("Signed in").to_string())],
                ),
                ui.foreground,
            ),
            CliState::SignedOut { .. } => (
                ui.warning,
                tr("Account: not signed in").to_string(),
                ui.warning,
            ),
            CliState::Missing => (
                ui.dim,
                tr("Install in terminal, then sign in").to_string(),
                ui.dim,
            ),
            _ => (ui.dim, tr("Account: —").to_string(), ui.dim),
        };

        let dot = |color: gpui::Hsla| div().flex_none().size(px(6.)).rounded(px(3.)).bg(color);
        let region_badge = match &verdict {
            Verdict::Allowed(c) | Verdict::Blocked(c) => Some(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_1()
                    .text_size(px(theme::TEXT_XS))
                    .text_color(if verdict.blocks() { ui.error } else { ui.dim })
                    .child(region_status::flag(&c.location.country, 11.))
                    .child(c.location.country.clone()),
            ),
            _ => None,
        };

        let id_default = id.clone();
        let id_action = id.clone();
        let radio = div()
            .id(SharedString::from(format!("welcome-default-{id}")))
            .flex()
            .items_center()
            .gap_2()
            .when(is_ready, |r| r.cursor_pointer())
            .when(!is_ready, |r| r.opacity(0.5))
            .child(
                div()
                    .size(px(14.))
                    .rounded(px(7.))
                    .border_1()
                    .border_color(if is_default { ui.accent } else { ui.dim })
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(is_default, |r| {
                        r.child(div().size(px(7.)).rounded(px(4.)).bg(ui.accent))
                    }),
            )
            .child(
                div()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(if is_default {
                        ui.foreground
                    } else {
                        ui.text_muted
                    })
                    .child(tr("Default agent")),
            )
            .when(is_ready, |r| {
                r.on_click(cx.listener(move |_, _, _, cx| {
                    let id = id_default.clone();
                    settings::update_agents(cx, |a| a.default = Some(id));
                    cx.defer(check_every_window);
                    cx.notify();
                }))
            });

        let action_btn: Option<AnyElement> = match &runtime.cli {
            CliState::Ready { .. } => Some(
                ui::text_button(
                    SharedString::from(format!("welcome-switch-acct-{id}")),
                    tr("Switch account"),
                    false,
                    ui,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.run_login(id_action.clone(), window, cx);
                }))
                .into_any_element(),
            ),
            CliState::SignedOut { .. } => Some(
                ui::primary_button(
                    SharedString::from(format!("welcome-sign-in-{id}")),
                    tr("Sign in in terminal"),
                    true,
                    ui,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.run_login(id_action.clone(), window, cx);
                }))
                .into_any_element(),
            ),
            CliState::Missing if !desc.install_commands.is_empty() => Some(
                ui::primary_button(
                    SharedString::from(format!("welcome-install-{id}")),
                    tr("Install in terminal"),
                    true,
                    ui,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.run_install(id_action.clone(), window, cx);
                }))
                .into_any_element(),
            ),
            CliState::Failed(_) | CliState::NoGitBash => Some(
                ui::text_button(
                    SharedString::from(format!("welcome-retry-{id}")),
                    tr("Check Again"),
                    false,
                    ui,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.check_agent(&id_action, cx);
                }))
                .into_any_element(),
            ),
            _ => None,
        };

        div()
            .flex_1()
            .min_w(px(280.))
            .p_4()
            .rounded(px(ui::RADIUS_LG))
            .bg(ui.hover)
            .border_1()
            .border_color(if is_default {
                UiColors::tint(ui.accent, 0.5)
            } else {
                ui.island_border
            })
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(icons::agent_avatar_tile(desc, 38., 18., 9., ui))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(ui.foreground)
                                            .child(desc.full_name.clone()),
                                    )
                                    .child(
                                        div()
                                            .px(px(7.))
                                            .py(px(1.))
                                            .rounded(px(RADIUS_SM))
                                            .bg(status_bg)
                                            .text_size(px(theme::TEXT_XS))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(status_fg)
                                            .child(status_label),
                                    ),
                            )
                            .children(subtitle.map(|subtitle| {
                                div()
                                    .truncate()
                                    .text_size(px(theme::TEXT_SM))
                                    .text_color(ui.dim)
                                    .child(subtitle)
                            })),
                    ),
            )
            .child(
                div()
                    .px_3()
                    .py_2p5()
                    .rounded(px(RADIUS_MD))
                    .bg(ui.input_background)
                    .border_1()
                    .border_color(ui.input_border)
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .text_size(px(theme::TEXT_SM))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .when(!path_text.is_empty(), |r| r.flex_shrink_0())
                                    .when(path_text.is_empty(), |r| r.min_w_0())
                                    .child(dot(found_dot))
                                    .child(
                                        div()
                                            .when(path_text.is_empty(), |r| r.truncate())
                                            .text_color(ui.foreground)
                                            .child(found_text),
                                    ),
                            )
                            .when(!path_text.is_empty(), |r| {
                                r.child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_right()
                                        .font_family(theme::code_font())
                                        .text_size(px(theme::TEXT_XS))
                                        .text_color(ui.dim)
                                        .child(path_text),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .min_w_0()
                                    .child(dot(acct_dot))
                                    .child(
                                        div().truncate().text_color(acct_color).child(acct_text),
                                    ),
                            )
                            .children(region_badge),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(radio)
                    .children(action_btn),
            )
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

impl Render for ClaudeStep {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.terminal_done {
            cx.defer_in(window, |this, window, cx| this.close_terminal(window, cx));
        }
        let ui = Theme::ui(cx);
        let factories = crate::base::agent_registry::all_factories(cx);
        let default_factory = crate::base::agent_registry::default_factory(cx);
        let default_desc = default_factory.descriptor().clone();
        let default_id = default_desc.id.as_str().to_string();
        let any_ready = self
            .states
            .values()
            .any(|s| matches!(s.cli, CliState::Ready { .. }));

        let refusal_banner = self.region_refusal.as_ref().map(|(aid, refusal)| {
            let aid = aid.clone();
            div()
                .px_3()
                .py_2()
                .rounded(px(RADIUS_MD))
                .bg(UiColors::tint(ui.error, 0.12))
                .border_1()
                .border_color(UiColors::tint(ui.error, 0.35))
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .text_size(px(theme::TEXT_SM))
                .child(div().text_color(ui.foreground).child(refusal.reason()))
                .child(
                    ui::text_button("welcome-region-retry", tr("Check Again"), false, ui).on_click(
                        cx.listener(move |this, _, window, cx| {
                            this.region_refusal = None;
                            region_guard::check_again(cx);
                            this.run_login(aid.clone(), window, cx);
                        }),
                    ),
                )
        });

        // Live preview bar showing how editor & plugin buttons will read with the chosen default.
        let preview_chip = |label: String| {
            div()
                .px(px(9.))
                .py(px(4.))
                .rounded(px(RADIUS_SM))
                .bg(ui.input_background)
                .border_1()
                .border_color(ui.input_border)
                .flex()
                .items_center()
                .gap_1p5()
                .text_size(px(theme::TEXT_XS + 0.5))
                .text_color(ui.foreground)
                .child(crate::base::icons::agent_brand_icon(&default_desc, 12., ui))
                .child(label)
        };
        let preview_bar = div()
            .px_4()
            .py_3()
            .rounded(px(RADIUS_MD))
            .border_1()
            .border_color(ui.island_border)
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.dim)
            .when(any_ready, |bar| {
                bar.child(tr("Interface buttons will show:"))
                    .child(preview_chip(trf("Explain with {0}", &[&default_desc.name])))
                    .child(preview_chip(trf("Reply with {0}", &[&default_desc.name])))
                    .child(preview_chip(trf(
                        "Discuss task with {0}",
                        &[&default_desc.name],
                    )))
            })
            .when(!any_ready, |bar| {
                bar.child(tr(
                    "No agent connected yet — you can connect one now or later in Settings → Agents.",
                ))
                .child(
                    ui::text_button("welcome-check-all", tr("Check Again"), false, ui)
                        .on_click(cx.listener(|this, _, _, cx| this.check_all(cx))),
                )
            });

        div()
            .id("welcome-claude")
            .on_action(
                cx.listener(|this, _: &ClosePane, window, cx| this.close_terminal(window, cx)),
            )
            .size_full()
            .overflow_y_scroll()
            .p(px(28.))
            .flex()
            .flex_col()
            .gap_4()
            .child(heading(
                tr("Setup · Agents"),
                tr("Connect an agent for coding"),
                tr("Flux works with local coding agents using your subscription or key. You can connect several and switch anytime — the default agent's name appears on editor and plugin buttons."),
                ui,
            ))
            .children(refusal_banner)
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .children(
                        factories
                            .iter()
                            .map(|f| self.render_agent_card(f, &default_id, cx)),
                    ),
            )
            .children(
                self.terminal
                    .as_ref()
                    .map(|terminal| self.render_terminal(terminal, cx)),
            )
            .child(preview_bar)
    }
}

/// The keys the guide takes for itself (→ ← ↵ Esc) go to the inline terminal while it has focus.
fn bind_keys(cx: &mut App) {
    static BOUND: Once = Once::new();
    BOUND.call_once(|| {
        let terminal = format!("{CONTEXT} > Terminal");
        crate::base::keymap::bind_keys(
            cx,
            ["enter", "left", "right", "escape"]
                .map(|key| KeyBinding::new(key, NoAction, Some(terminal.as_str()))),
        );
    });
}

/// A pulsing dot while waiting for sign-in.
fn busy_dot(id: &'static str, ui: UiColors) -> AnyElement {
    let dot = div().flex_none().size(px(8.)).rounded(px(4.)).bg(ui.accent);
    if !crate::base::motion::enabled() {
        return dot.into_any_element();
    }
    dot.with_animation(
        id,
        Animation::new(Duration::from_millis(900)).repeat(),
        |dot, delta| dot.opacity(0.3 + 0.7 * (1. - (2. * delta - 1.).abs())),
    )
    .into_any_element()
}

/// The Flux window in front (or the last one opened, when none is in front: a scenario).
pub(super) fn front_workspace(cx: &App) -> Option<WindowHandle<Workspace>> {
    cx.window_stack()
        .unwrap_or_default()
        .into_iter()
        .find_map(|window| window.downcast::<Workspace>())
        .or_else(|| {
            cx.windows()
                .into_iter()
                .rev()
                .find_map(|window| window.downcast::<Workspace>())
        })
}

/// Every Flux window refreshes its agents and default factory so chats work without a restart.
fn check_every_window(cx: &mut App) {
    for window in cx.windows() {
        if let Some(handle) = window.downcast::<Workspace>() {
            handle
                .update(cx, |workspace, _, cx| {
                    workspace.claude.update(cx, |store, cx| {
                        store.refresh_default_factory(cx);
                        store.check(cx);
                    })
                })
                .ok();
        }
    }
}

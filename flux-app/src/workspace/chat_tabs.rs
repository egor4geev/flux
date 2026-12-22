use gpui::{
    AnyElement, App, ClickEvent, Context, Entity, MouseButton, MouseDownEvent, MouseUpEvent,
    SharedString, Window, div, prelude::*, px,
};

use super::{TabItem, Workspace, close_button, label, tab_shell};
use crate::agents::chat::{AgentChat, DraggedAgentChat};
use crate::agents::{self, AgentStore};
use crate::base::components as ui;
use crate::base::components::RADIUS_SM;
use crate::base::motion::TransitionExt;
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::{tr, trf};

impl Workspace {
    // --- Moving chats ---

    /// A chat's tab dropped on the tab strip: it moves along it where the marker shows.
    pub(super) fn drop_claude(
        &mut self,
        chat: Entity<AgentChat>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let index = self.take_tab_drop();
        if let Some(from) = self
            .tabs
            .iter()
            .position(|tab| tab.item.claude() == Some(&chat))
        {
            self.move_tab(from, index, window, cx);
        }
    }

    // --- Sessions ---

    /// Closing a chat's tab (its ×, middle click, Close Session) drops the view, not the session
    /// (part «Пульт Claude»): one that works, waits for the user or runs a background task goes on
    /// in the console; an idle one is unloaded — its process stops, opening it resumes it.
    pub(super) fn close_claude_chat(
        &mut self,
        chat: Entity<AgentChat>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let session = chat.read(cx).session().clone();
        self.drop_claude_chat(&chat, window, cx);
        if !AgentStore::keeps_running(session.read(cx)) {
            self.claude
                .update(cx, |store, cx| store.unload(&session, cx));
        }
        self.save_claude_sessions(cx);
    }

    /// A chat's tab and view go; its session stays.
    pub(super) fn drop_claude_chat(
        &mut self,
        chat: &Entity<AgentChat>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.claude_chat_subscriptions
            .retain(|(known, _)| known != chat);
        if let Some(index) = self
            .tabs
            .iter()
            .position(|tab| tab.item.claude() == Some(chat))
        {
            self.remove_tab_at(index, window, cx);
        }
    }

    /// Closing a chat's tab: as closing the chat.
    pub(super) fn close_claude_tab(
        &mut self,
        chat: Entity<AgentChat>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_claude_chat(chat, window, cx)
    }

    /// Rename…: the session's title, as `/rename` sets it.
    pub(super) fn rename_claude_session(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(chat) = self.current_claude_chat(window, cx) else {
            return;
        };
        let session = chat.read(cx).session().clone();
        self.rename_session(session, window, cx);
    }

    /// The Rename dialog for a session (the chat's, the console's F2).
    pub(super) fn rename_session(
        &mut self,
        session: Entity<crate::agents::session::AgentSession>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let old = session.read(cx).title().to_string();
        self.toggle_dialog(window, cx, move |window, cx| {
            crate::base::input_dialog::InputDialog::new(
                tr("Rename Session"),
                tr("Session name"),
                window,
                cx,
            )
            .text(&old, cx)
            .confirm_label(tr("Rename"))
            .validate(
                |name, _, _| {
                    if name.trim().is_empty() {
                        Err(tr("Enter a name").into())
                    } else {
                        Ok(())
                    }
                },
                cx,
            )
            .on_confirm(move |name, _, _, cx| {
                session.update(cx, |session, cx| session.rename(name, cx));
            })
        });
    }

    /// "Open in Terminal": the session goes on in the terminal CLI (`claude --resume <id>`) for
    /// what only the terminal does; its process here stops (writing in the chat resumes it).
    pub(super) fn open_claude_in_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(chat) = self.current_claude_chat(window, cx) else {
            return;
        };
        let session = chat.read(cx).session().clone();
        self.session_in_terminal(session, window, cx);
    }

    /// A session goes on in the terminal CLI; its process here stops.
    pub(super) fn session_in_terminal(
        &mut self,
        session: Entity<crate::agents::session::AgentSession>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (factory, cwd, id) = {
            let session = session.read(cx);
            (
                session.factory().clone(),
                session.model().info.cwd.clone(),
                session.session_id().map(str::to_string),
            )
        };
        let agent_id = factory.descriptor().id.as_str();
        let found = self
            .claude
            .read(cx)
            .agent_state(agent_id)
            .is_some_and(|state| state.cli.executable().is_some());
        if !found {
            return;
        }
        let settings = crate::base::agent_registry::agent_settings(agent_id, cx);
        let Some(cmd) = factory.terminal_resume_command(&settings, &cwd, id.as_deref()) else {
            return;
        };
        session.update(cx, |session, cx| {
            session.shutdown();
            cx.notify();
        });
        self.claude.update(cx, |_, cx| cx.notify());
        let command = agents::format_terminal_command(&cmd);
        self.claude_in_terminal(factory, command, window, cx);
    }

    /// "Sign In": `claude auth login` in a new terminal (it opens the browser); Flux checks the
    /// sign-in until it is there.
    pub(super) fn claude_sign_in(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.claude.read(cx).cli().executable().is_none() {
            return self.claude.update(cx, |store, cx| store.check(cx));
        }
        let factory = self.claude.read(cx).factory().clone();
        let settings =
            crate::base::agent_registry::agent_settings(factory.descriptor().id.as_str(), cx);
        let Some(cmd) = factory.login_command(&settings) else {
            return self.claude.update(cx, |store, cx| store.check(cx));
        };
        let agent_name = factory.descriptor().name.clone();
        let command = agents::format_terminal_command(&cmd);
        let this = cx.weak_entity();
        let handle = window.window_handle();
        // Part «Флаг страны»: signing in talks to the agent's backend too.
        crate::base::region_guard::when_allowed_for(
            factory.descriptor().id.as_str(),
            cx,
            move |outcome, cx| {
                handle
                    .update(cx, |_, window, cx| {
                        this.update(cx, |this, cx| match outcome {
                            Ok(()) => {
                                this.type_in_terminal(command, true, window, cx);
                                this.claude.update(cx, |store, cx| store.watch_sign_in(cx));
                            }
                            Err(refusal) => this.notify(
                                crate::base::region_guard::notification_for(&agent_name, &refusal),
                                cx,
                            ),
                        })
                    })
                    .ok();
            },
        );
    }

    /// Runs a session's terminal CLI once the country check of its agent (`factory`) allows it
    /// (part «Флаг страны»); blocked — a notification says why.
    pub(super) fn claude_in_terminal(
        &mut self,
        factory: std::sync::Arc<dyn flux_agent::AgentFactory>,
        command: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let agent_name = factory.descriptor().name.clone();
        let this = cx.weak_entity();
        let handle = window.window_handle();
        crate::base::region_guard::when_allowed_for(
            factory.descriptor().id.as_str(),
            cx,
            move |outcome, cx| {
                handle
                    .update(cx, |_, window, cx| {
                        this.update(cx, |this, cx| match outcome {
                            Ok(()) => this.type_in_terminal(command, true, window, cx),
                            Err(refusal) => this.notify(
                                crate::base::region_guard::notification_for(&agent_name, &refusal),
                                cx,
                            ),
                        })
                    })
                    .ok();
            },
        );
    }

    /// A new terminal in the panel with `text` typed at its prompt (`run` — and run).
    pub(super) fn type_in_terminal(
        &mut self,
        text: String,
        run: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.terminal_open = true;
        self.git_open = false;
        self.terminal_panel.update(cx, |panel, cx| {
            panel.new_terminal_typing(text, run, window, cx)
        });
        cx.notify();
    }

    // --- Drawing ---

    /// An agent chat in the editor's tabs: its agent glyph, title (or "New session [Agent]" for
    /// a draft), status dot, and close button.
    pub(super) fn render_claude_tab(
        &self,
        index: usize,
        chat: &Entity<AgentChat>,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let active = index == self.active;
        let session_entity = chat.read(cx).session().clone();
        let session = session_entity.read(cx);
        let desc = session.descriptor().clone();
        let is_draft = session.is_draft();
        let title: SharedString = if is_draft {
            tr("New session").into()
        } else {
            session.title()
        };
        let glance = crate::agents::status::glance(session.model());
        let finished = self.claude.read(cx).finished_at(session_entity.entity_id());
        let status_tooltip = crate::agents::status::tooltip(session_entity.clone(), finished, true);
        let tab_tooltip = crate::agents::status::tooltip(session_entity.clone(), finished, false);
        let close = close_button(TabItem::Agent(chat.clone()), active, None, cx);
        let dragged = DraggedAgentChat {
            chat: chat.clone(),
            title: title.clone(),
        };
        let (activate, middle_close) = (chat.clone(), chat.clone());
        let draft_badge = is_draft.then(|| {
            let brand = crate::base::icons::agent_brand_color(&desc, ui);
            let tint = if matches!(desc.icon, flux_agent::AgentIcon::ChatGpt) {
                0.10
            } else {
                0.16
            };
            div()
                .flex_none()
                .px(px(6.))
                .py(px(1.))
                .rounded(px(RADIUS_SM))
                .bg(UiColors::tint(brand, tint))
                .text_size(px(theme::TEXT_XS))
                .text_color(brand)
                .child(desc.name.clone())
        });
        // The session's status (part 10.2): what works or waits; a click shows it in the chat.
        let status = (!is_draft).then(|| {
            let chat = chat.clone();
            let target = glance.target;
            div()
                .id(("tab-claude-status", chat.entity_id()))
                .flex_none()
                .child(crate::agents::status::glyph(
                    &glance,
                    false,
                    ("tab-claude-dot", chat.entity_id()),
                    ui,
                ))
                .tooltip(status_tooltip)
                .when_some(target, |status, target| {
                    status.cursor_pointer().on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            let index = this
                                .tabs
                                .iter()
                                .position(|tab| tab.item.claude() == Some(&chat));
                            if let Some(index) = index {
                                this.activate(index, window, cx);
                            }
                            chat.update(cx, |chat, cx| chat.reveal_activity(target, window, cx));
                        }),
                    )
                })
        });
        tab_shell(chat.entity_id(), active, ui)
            .tooltip(tab_tooltip)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                    let index = this
                        .tabs
                        .iter()
                        .position(|tab| tab.item.claude() == Some(&activate));
                    if let Some(index) = index {
                        this.activate(index, window, cx);
                    }
                }),
            )
            // A double click renames the session (as "Rename…" in its menu).
            .on_click(|event: &ClickEvent, window, cx| {
                if event.click_count() == 2 {
                    window.dispatch_action(Box::new(agents::RenameSession), cx)
                }
            })
            .on_mouse_up(
                MouseButton::Middle,
                cx.listener(move |this, _: &MouseUpEvent, window, cx| {
                    this.close_claude_chat(middle_close.clone(), window, cx)
                }),
            )
            .on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
            .child(if active {
                crate::base::icons::agent_brand_icon(&desc, 14., ui)
            } else {
                div()
                    .flex_none()
                    .opacity(0.7)
                    .child(crate::base::icons::agent_brand_icon(&desc, 14., ui))
                    .into_any_element()
            })
            .child(label(&title))
            .children(draft_badge)
            .children(status)
            .child(close)
    }

    /// The status bar's agent item: active chat's agent (or waiting/working/default agent) with
    /// icon, name, and subscription limits inline; state and context stay in the tooltip.
    pub(super) fn render_claude_status(
        &self,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        if !agents::enabled(cx) {
            return None;
        }
        let ui = Theme::ui(cx);
        let store = self.claude.read(cx);
        let focus_session = self.claude_status_focus_session(store, cx);
        let desc = focus_session
            .as_ref()
            .map(|s| s.read(cx).descriptor().clone())
            .unwrap_or_else(|| {
                crate::base::agent_registry::default_factory(cx)
                    .descriptor()
                    .clone()
            });
        let agent_id = desc.id.as_str().to_string();
        let show_limits = agent_id != "claude" || crate::base::settings::claude(cx).show_limits;
        let limits = agents::limits_for(&agent_id, cx)
            .filter(|_| show_limits)
            .cloned();
        let (state_label, context_pct) =
            Self::claude_status_state(focus_session.as_ref(), store, cx);
        if focus_session.is_none() && state_label.is_none() && limits.is_none() {
            return None;
        }
        let target = focus_session.as_ref().map(|s| s.entity_id());
        let mut tooltip = desc.full_name.clone();
        if let Some(label) = state_label {
            tooltip.push_str(" — ");
            tooltip.push_str(label);
        }
        if let Some(pct) = context_pct {
            tooltip.push('\n');
            tooltip.push_str(&trf("Context {0}%", &[&pct]));
        }
        let windows = Self::claude_limit_windows(limits.as_ref(), ui, &mut tooltip);
        let store_for_click = self.claude.clone();
        let click_agent = agent_id;
        Some(
            div().flex_none().pr_1().child(
                div()
                    .id("status-claude")
                    .h(px(20.))
                    .px_1p5()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .rounded(px(RADIUS_SM))
                    .cursor_pointer()
                    .text_size(px(theme::TEXT_SM))
                    .hover(move |style| style.bg(ui.hover))
                    .tooltip(ui::tooltip(tooltip, None))
                    .on_click(move |_, window, cx| {
                        store_for_click.update(cx, |store, cx| {
                            store.refresh_limits_now(&click_agent, cx);
                        });
                        match target {
                            Some(id) => {
                                window.dispatch_action(Box::new(agents::ShowSession(id)), cx)
                            }
                            None => window.dispatch_action(Box::new(agents::ToggleClaude), cx),
                        }
                    })
                    .child(crate::base::icons::agent_brand_icon(&desc, 13., ui))
                    .child(div().text_color(ui.foreground).child(desc.name))
                    .children(windows),
            ),
        )
    }

    /// The session whose agent the status bar highlights: the active chat, else one waiting for
    /// the user, else one currently working.
    fn claude_status_focus_session(
        &self,
        store: &AgentStore,
        cx: &App,
    ) -> Option<Entity<crate::agents::session::AgentSession>> {
        self.tabs
            .get(self.active)
            .and_then(|tab| tab.item.claude())
            .map(|chat| chat.read(cx).session().clone())
            .or_else(|| {
                store
                    .sessions()
                    .iter()
                    .find(|session| {
                        session.read(cx).model().status == flux_agent::Status::WaitingForUser
                    })
                    .cloned()
            })
            .or_else(|| {
                store
                    .sessions()
                    .iter()
                    .find(|session| session.read(cx).model().is_working())
                    .cloned()
            })
    }

    /// What the status bar's agent item says of its session: the state ("Working…", "Waiting for
    /// you", "Done") and how full its context is; without a session, the state of all of them.
    fn claude_status_state(
        focus_session: Option<&Entity<crate::agents::session::AgentSession>>,
        store: &AgentStore,
        cx: &App,
    ) -> (Option<&'static str>, Option<u32>) {
        if let Some(session) = focus_session {
            let s = session.read(cx);
            let model = s.model();
            let st = match model.status {
                flux_agent::Status::WaitingForUser => Some(tr("Waiting for you")),
                flux_agent::Status::Working { .. } | flux_agent::Status::Starting => {
                    Some(tr("Working…"))
                }
                flux_agent::Status::Idle if !model.entries.is_empty() => Some(tr("Done")),
                _ => None,
            };
            let ctx = model
                .context
                .filter(|_| s.capabilities().context_usage)
                .map(|u| (u.fraction() * 100.).round() as u32);
            (st, ctx)
        } else {
            let st = match store.activity(cx) {
                agents::Activity::Working => Some(tr("Working…")),
                agents::Activity::Waiting => Some(tr("Waiting for you")),
                _ => None,
            };
            (st, None)
        }
    }

    /// The subscription limits of the status bar's agent item, inline: "· 5h 12%" in the color of
    /// its level; each one also goes to the `tooltip`.
    fn claude_limit_windows(
        limits: Option<&flux_agent::RateLimits>,
        ui: UiColors,
        tooltip: &mut String,
    ) -> Vec<AnyElement> {
        let now = std::time::SystemTime::now();
        let level_color = |utilization: f32| match agents::limit_level(utilization) {
            agents::LimitLevel::Normal => ui.text_muted,
            agents::LimitLevel::Warning => ui.warning,
            agents::LimitLevel::Critical => ui.error,
        };
        let mut windows: Vec<AnyElement> = Vec::new();
        if let Some(limits) = limits {
            for (short, long, window) in [
                (tr("5h"), tr("5-hour limit"), limits.five_hour),
                (tr("7d"), tr("Weekly limit"), limits.seven_day),
            ] {
                let Some(window) = window else {
                    continue;
                };
                tooltip.push('\n');
                tooltip.push_str(&trf(
                    "{0}: {1}%, resets {2}",
                    &[
                        &long,
                        &agents::percent(window.utilization),
                        &agents::resets_in(window.resets_at, now),
                    ],
                ));
                let percent = format!("{}%", agents::percent(window.utilization));
                windows.push(
                    div()
                        .id(short)
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(div().text_color(ui.dim).child(format!("· {short}")))
                        .child(
                            div()
                                .child(crate::base::motion::Appear::fade().apply(
                                    SharedString::from(percent.clone()),
                                    div().child(percent),
                                ))
                                .with_transition(
                                    "color",
                                    level_color(window.utilization),
                                    crate::base::motion::FADE,
                                    |percent, color| percent.text_color(color),
                                ),
                        )
                        .into_any_element(),
                );
            }
        }
        windows
    }
}

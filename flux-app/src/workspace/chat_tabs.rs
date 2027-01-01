use gpui::{
    ClickEvent, Context, Div, Entity, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, Point,
    SharedString, Stateful, Window, div, prelude::*, px,
};

use super::areas::placing_entries;
use super::islands::BottomTool;
use super::{CloseTab, TabItem, Workspace, tab_name, tab_shell};
use crate::agents::chat::{AgentChat, DraggedAgentChat};
use crate::agents::console::{SessionRef, folder_submenu};
use crate::agents::{self, AgentStore};
use crate::base::components;
use crate::base::context_menu::ContextMenu;
use crate::base::icons::{IconName, icon};
use crate::base::notification_center::NotificationGroup;
use crate::base::notifications::Notification;
use crate::base::theme::Theme;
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
                IconName::Pencil,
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
        session.update(cx, |session, cx| session.hand_over(cx));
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
        self.open_bottom(BottomTool::Terminal);
        self.terminal_panel.update(cx, |panel, cx| {
            panel.new_terminal_typing(text, run, window, cx)
        });
        cx.notify();
    }

    /// The current chat's session goes to a folder of the console, or out of its folder.
    pub(super) fn move_chat_to_folder(
        &mut self,
        folder: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(chat) = self.current_claude_chat(window, cx) else {
            return;
        };
        let session = SessionRef::Live(chat.read(cx).session().clone());
        self.claude.update(cx, |store, cx| {
            store.move_session_to_folder(&session, folder, cx);
        });
    }

    /// "Close Other Chats": every chat's tab but the current one's and the pinned ones.
    pub(super) fn close_other_chats(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(current) = self.current_claude_chat(window, cx) else {
            return;
        };
        for chat in self.claude_chats(cx) {
            if chat != current && !self.is_pinned(chat.entity_id()) {
                self.close_claude_chat(chat, window, cx);
            }
        }
    }

    /// "Show in the Agents Console": its session's row, selected and in sight.
    pub(super) fn show_in_console(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(chat) = self.current_claude_chat(window, cx) else {
            return;
        };
        let session = chat.read(cx).session().clone();
        self.show_console(window, cx);
        self.claude_console
            .update(cx, |console, cx| console.reveal_session(&session, cx));
    }

    /// The menu of a chat's tab: the session's own entries (part 2B), then the areas (part 2A).
    fn open_claude_tab_menu(
        &mut self,
        chat: &Entity<AgentChat>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(index) = self
            .tabs
            .iter()
            .position(|tab| tab.item.claude() == Some(chat))
        else {
            return;
        };
        self.activate(index, window, cx);
        let area = self.areas.focused();
        let pinned = self.tabs[index].pinned;
        let id = chat.entity_id();
        let mut chats = self.claude_chats(cx).into_iter();
        let others = chats.any(|chat| chat.entity_id() != id && !self.is_pinned(chat.entity_id()));
        let session = chat.read(cx).session().clone();
        // A subagent stands under its parent, wherever that one is.
        let alone = self.claude.read(cx).parent_of_live(&session, cx).is_none();
        let session = SessionRef::Live(session);
        let muted = Theme::ui(cx).text_muted;
        let menu = cx.new(|cx| {
            let mut menu = ContextMenu::new(window, cx)
                .entry(tr("Rename…"), agents::RenameSession)
                .icon(IconName::Pencil);
            if alone {
                let store = self.claude.read(cx);
                let to = agents::actions::MoveChatToFolder;
                menu = folder_submenu(menu, store, &session, muted, cx, to);
            }
            let menu = menu
                .separator()
                .entry(tr("Close Tab"), CloseTab)
                .icon(IconName::Close)
                .entry_if(
                    others,
                    tr("Close Other Chats"),
                    agents::actions::CloseOtherChats,
                );
            placing_entries(menu, pinned, area)
                .separator()
                .entry(
                    tr("Show in the Agents Console"),
                    agents::actions::ShowInConsole,
                )
                .icon(IconName::Agents)
        });
        self.show_menu(menu, position, window, cx);
    }

    // --- Drawing ---

    /// A new chat for the user of one closed by a text from outside: the same agent, model, effort
    /// and mode, none of what was read. The closed one stays.
    pub(super) fn open_clean_chat(&mut self, chat: &Entity<AgentChat>, cx: &mut Context<Self>) {
        let (agent, name, options) = {
            let session = chat.read(cx).session().read(cx);
            let name = session.descriptor().name.clone();
            let info = &session.model().info;
            let options = (info.model.clone(), info.effort.clone(), info.mode.clone());
            (session.agent_id().as_str().to_string(), name, options)
        };
        let started = self.claude.update(cx, |store, cx| {
            store.new_session_for(Some(&agent), None, cx)
        });
        let Some(session) = started else {
            let enabled = crate::base::agent_registry::agent_settings(&agent, cx).enabled;
            let why = match enabled {
                true => trf("{0} isn't ready", &[&name]),
                false => trf("{0} is turned off", &[&name]),
            };
            let notification = Notification::warning(tr("Couldn't open a new chat"))
                .body(why)
                .group(NotificationGroup::Agents);
            self.notify(notification, cx);
            return;
        };
        let (model, effort, mode) = options;
        session.update(cx, |session, cx| {
            if model.is_some() {
                session.set_model(model, cx);
            }
            if effort.is_some() {
                session.set_effort(effort, cx);
            }
            if !mode.is_empty() {
                session.set_mode(mode, cx);
            }
        });
    }

    /// A lock on the tab of a chat closed to running by a text from outside, while its note is there.
    fn tab_lock(chat: &Entity<AgentChat>, cx: &Context<Self>) -> Option<Stateful<Div>> {
        let ui = Theme::ui(cx);
        chat.read(cx).session().read(cx).blocked_call()?;
        Some(
            div()
                .id(("tab-claude-lock", chat.entity_id()))
                .flex_none()
                .child(icon(IconName::Lock, ui.warning).size(px(12.)))
                .tooltip(components::tooltip(
                    tr("There is text from outside in the chat: running is blocked"),
                    None,
                )),
        )
    }

    /// An agent chat in the editor's tabs: its agent glyph, title (or "New chat" for
    /// a draft), status dot, and close button.
    pub(super) fn render_claude_tab(
        &self,
        index: usize,
        chat: &Entity<AgentChat>,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let look = self.tab_look(index);
        let active = look.in_sight();
        let session_entity = chat.read(cx).session().clone();
        let session = session_entity.read(cx);
        let desc = session.descriptor().clone();
        let is_draft = session.is_draft();
        let title: SharedString = if is_draft {
            tr("New chat").into()
        } else {
            session.title()
        };
        let glance = crate::agents::status::glance(session.model());
        let finished = self.claude.read(cx).finished_at(session_entity.entity_id());
        let status_tooltip = crate::agents::status::tooltip(session_entity.clone(), finished, true);
        let tab_tooltip = crate::agents::status::tooltip(session_entity.clone(), finished, false);
        let close = self.close_button(TabItem::Agent(chat.clone()), look, None, cx);
        let dragged = DraggedAgentChat {
            chat: chat.clone(),
            title: title.clone(),
        };
        let (activate, middle_close, menu_for) = (chat.clone(), chat.clone(), chat.clone());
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
        tab_shell(chat.entity_id(), look, ui)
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
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.open_claude_tab_menu(&menu_for, event.position, window, cx)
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
            .child(tab_name(&title))
            .children([Self::tab_lock(chat, cx), status].into_iter().flatten())
            .child(close)
    }
}

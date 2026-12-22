use gpui::prelude::*;
use gpui::{AnyElement, App, ClickEvent, Context, Entity, SharedString, div, px};

use crate::api::{AgentChatEvent, AgentStoreEvent, SessionRef};
use crate::mailbox::PauseReason;
use crate::session::AgentSession;
use crate::ui::chat::AgentChat;
use crate::{AgentStore, agent_view, transcript};
use flux_base::components as ui;
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, Theme, UiColors};

impl AgentChat {
    /// Interactive chats share a store. Embedded automation builders do not.
    pub fn with_mailbox(mut self, store: &Entity<AgentStore>, cx: &mut Context<Self>) -> Self {
        let mut pause = mailbox_pause(self.session.read(cx), store.read(cx), cx);
        self._subscriptions.push(cx.subscribe(
            store,
            move |this, store, event: &AgentStoreEvent, cx| {
                if !matches!(event, AgentStoreEvent::Changed) {
                    return;
                }
                let session = this.session.read(cx);
                let current = mailbox_pause(session, store.read(cx), cx);
                // Changes to the parent title or its availability can update a visible link.
                if current != pause || (session.is_subagent() && cx.entity_drawn(cx.entity_id())) {
                    pause = current;
                    cx.notify();
                }
            },
        ));
        self.store = Some(store.clone());
        self
    }

    pub(in crate::ui::chat) fn render_header(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.agents.is_empty() {
            return agent_view::render_header(self, cx);
        }
        let store = self.store.as_ref()?;
        let session = self.session.read(cx);
        let ui = Theme::ui(cx);
        let parent = self.parent_link(store.read(cx), ui, cx);
        let banner = mailbox_pause(session, store.read(cx), cx)
            .map(|(id, reason, count)| self.pause_banner(id, reason, count, ui, cx));
        if parent.is_none() && banner.is_none() {
            return None;
        }
        Some(
            div()
                .flex_none()
                .flex()
                .flex_col()
                .children(parent)
                .children(banner)
                .into_any_element(),
        )
    }

    fn parent_link(
        &self,
        store: &AgentStore,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let policy = self.session.read(cx).subagent_policy()?;
        let id = policy.parent_session_id.as_str();
        let parent = store
            .live_session(id, cx)
            .or_else(|| store.session(policy.parent_entity_id?).cloned())
            .map(SessionRef::Live)
            .or_else(|| store.find_saved_for_mailbox(id).map(SessionRef::Saved));
        let title: SharedString = match &parent {
            Some(SessionRef::Live(session)) => session.read(cx).title(),
            Some(SessionRef::Saved(saved)) => saved.title.clone().into(),
            None => tr("Parent unavailable").into(),
        };
        let label = if parent.is_some() {
            trf("Parent · {0}", &[&title])
        } else {
            title.to_string()
        };
        let link = div()
            .id(("mailbox-parent", self.session.entity_id()))
            .min_w_0()
            .flex()
            .items_center()
            .gap_1()
            .px_2()
            .h(px(ui::ICON_BUTTON_SIZE))
            .rounded(px(ui::RADIUS_SM))
            .text_color(ui.text_muted)
            .when_some(parent, |link, parent| {
                link.cursor_pointer()
                    .hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
                    .tooltip(ui::tooltip(trf("Open parent chat · {0}", &[&title]), None))
                    .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                        cx.emit(AgentChatEvent::OpenSession(parent.clone()));
                    }))
            })
            .child(
                icon(IconName::ArrowLeft, ui.text_muted)
                    .size(px(14.))
                    .flex_none(),
            )
            .child(div().min_w_0().truncate().child(label));
        let branch = policy.worktree_path.as_ref().map(|path| {
            let name = path
                .file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy()
                .into_owned();
            div()
                .id(("mailbox-worktree", self.session.entity_id()))
                .min_w_0()
                .max_w(gpui::relative(0.5))
                .flex()
                .items_center()
                .gap_1()
                .text_color(ui.text_muted)
                .tooltip(ui::tooltip(path.display().to_string(), None))
                .child(icon(IconName::Branch, ui.violet).size(px(13.)).flex_none())
                .child(div().min_w_0().truncate().child(name))
        });
        Some(
            div()
                .flex()
                .items_center()
                .gap_2()
                .px_2()
                .py_1()
                .border_b_1()
                .border_color(ui.divider)
                .text_size(px(theme::TEXT_SM))
                .child(link)
                .children(branch)
                .into_any_element(),
        )
    }

    fn pause_banner(
        &self,
        id: String,
        reason: PauseReason,
        count: usize,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> AnyElement {
        let message = match reason {
            PauseReason::StoppedByUser => {
                trf("Agent queue paused after Stop · {0} queued", &[&count])
            }
            PauseReason::ExchangeLimitReached => {
                trf("Agent exchange limit reached · {0} queued", &[&count])
            }
        };
        let title = self.store.as_ref().and_then(|store| {
            if self.session.read(cx).cli_id() == Some(id.as_str()) {
                return None;
            }
            let store = store.read(cx);
            store
                .live_session(&id, cx)
                .map(|child| child.read(cx).title())
                .or_else(|| {
                    store
                        .find_saved_for_mailbox(&id)
                        .map(|child| child.title.into())
                })
        });
        let resume = ui::text_button(
            ("mailbox-resume", self.session.entity_id()),
            tr("Resume"),
            false,
            ui,
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            if let Some(store) = &this.store {
                store.update(cx, |store, cx| store.resume_mailbox(&id, cx));
            }
        }));
        transcript::column(
            div()
                .mt_2()
                .px_3()
                .py_2()
                .flex()
                .items_center()
                .gap_2()
                .rounded(px(ui::RADIUS_MD))
                .bg(UiColors::tint(ui.warning, 0.1))
                .text_size(px(theme::TEXT_SM))
                .child(icon(IconName::Clock, ui.warning).size(px(14.)).flex_none())
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .children(
                            title.map(|title| {
                                div().truncate().text_color(ui.text_muted).child(title)
                            }),
                        )
                        .child(message),
                )
                .child(resume),
        )
        .into_any_element()
    }
}

/// A Stop on a standalone conversation has no automatic messages to pause.
fn mailbox_pause(
    session: &AgentSession,
    store: &AgentStore,
    cx: &App,
) -> Option<(String, PauseReason, usize)> {
    let own = session.cli_id()?;
    let id = if store.mailbox_pause_reason(own).is_some()
        && (store.mailbox_queue_len(own) > 0
            || !store.children_of_session(own).is_empty()
            || store
                .sessions()
                .iter()
                .any(|child| child.read(cx).parent_session_id() == Some(own)))
    {
        own
    } else {
        store.paused_child(own)?
    };
    Some((
        id.to_owned(),
        store.mailbox_pause_reason(id)?,
        store.mailbox_queue_len(id),
    ))
}

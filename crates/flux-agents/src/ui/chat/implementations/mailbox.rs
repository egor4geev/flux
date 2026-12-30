use gpui::prelude::*;
use gpui::{AnyElement, App, ClickEvent, Context, Entity, SharedString, div, px};

use crate::agent_view::{Head, crumb, head_over, live_crumb, stop_button};
use crate::api::{AgentChatEvent, AgentStoreEvent, SessionRef};
use crate::composer::model_label;
use crate::mailbox::PauseReason;
use crate::session::AgentSession;
use crate::status::{GlanceState, Tone, glance, phrase_for};
use crate::ui::chat::AgentChat;
use crate::{AgentStore, agent_view, transcript};
use flux_base::components as ui;
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, agent_icon_name, icon};
use flux_base::theme::{self, Theme, UiColors};

impl AgentChat {
    /// Interactive chats share a store. Embedded automation builders do not.
    pub fn with_mailbox(mut self, store: &Entity<AgentStore>, cx: &mut Context<Self>) -> Self {
        let mut pause = mailbox_pause(self.session.read(cx), store.read(cx));
        self._subscriptions.push(cx.subscribe(
            store,
            move |this, store, event: &AgentStoreEvent, cx| {
                if !matches!(event, AgentStoreEvent::Changed) {
                    return;
                }
                let session = this.session.read(cx);
                let current = mailbox_pause(session, store.read(cx));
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
        let banner = mailbox_pause(session, store.read(cx))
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

    /// The session that started this one, open or saved.
    fn parent(&self, store: &AgentStore, cx: &App) -> Option<SessionRef> {
        let policy = self.session.read(cx).subagent_policy()?;
        let id = policy.parent_session_id.as_str();
        store
            .live_session(id, cx)
            .or_else(|| store.session(policy.parent_entity_id?).cloned())
            .map(SessionRef::Live)
            .or_else(|| store.find_saved_for_mailbox(id).map(SessionRef::Saved))
    }

    /// A subagent's chat: to the chat of the session that started it.
    pub(in crate::ui) fn open_parent(&mut self, cx: &mut Context<Self>) {
        let store = self.store.as_ref().map(|store| store.read(cx));
        if let Some(parent) = store.and_then(|store| self.parent(store, cx)) {
            cx.emit(AgentChatEvent::OpenSession(parent));
        }
    }

    fn parent_link(
        &self,
        store: &AgentStore,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let policy = self.session.read(cx).subagent_policy()?;
        let parent = self.parent(store, cx);
        let title: SharedString = match &parent {
            Some(SessionRef::Live(session)) => session.read(cx).title(),
            Some(SessionRef::Saved(saved)) => flux_base::markdown::plain_title(&saved.title).into(),
            None => tr("Parent unavailable").into(),
        };
        let link = crumb(
            ("mailbox-parent", self.session.entity_id()),
            title.clone(),
            true,
            ui,
        )
        .when(parent.is_some(), |link| {
            live_crumb(link, ui)
                .tooltip(ui::tooltip(trf("Open parent chat · {0}", &[&title]), None))
                .on_click(cx.listener(|chat, _: &ClickEvent, _, cx| chat.open_parent(cx)))
        });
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
        let head = self.subagent_head(branch.map(IntoElement::into_any_element), ui, cx);
        Some(head_over(vec![link.into_any_element()], head, ui))
    }

    /// Who this subagent is and how it goes, as over a subagent of the conversation.
    fn subagent_head(&self, place: Option<AnyElement>, ui: UiColors, cx: &Context<Self>) -> Head {
        let session = self.session.read(cx);
        let descriptor = session.descriptor();
        let model = session.model();
        let state = glance(model).state;
        let phrase = phrase_for(model, &descriptor.name, None);
        let working = matches!(state, GlanceState::Starting | GlanceState::Working);
        let stopped = crate::last_turn_stopped(&self.session, cx);
        let mark = match state {
            _ if working => None,
            GlanceState::Waiting => Some(IconName::Question),
            GlanceState::Failed => Some(IconName::Error),
            GlanceState::Stopped => Some(IconName::Stop),
            _ if stopped => Some(IconName::Stop),
            _ => Some(IconName::CheckCircle),
        };
        // At rest the phrase is empty: the console's row tells when it worked instead.
        let (words, tone) = match state {
            GlanceState::Idle if model.entries.is_empty() => (tr("Ready").into(), Tone::Muted),
            GlanceState::Idle if !stopped => (tr("Done").into(), Tone::Success),
            GlanceState::Idle | GlanceState::Stopped => (tr("Stopped").into(), Tone::Muted),
            _ => (phrase.text, phrase.tone),
        };
        let color = match tone {
            Tone::Accent => ui.accent_text,
            Tone::Warning => ui.warning,
            Tone::Success => ui.success,
            Tone::Error => ui.error,
            Tone::Muted => ui.text_muted,
        };
        let stop = working.then(|| {
            stop_button(("subagent-stop", self.session.entity_id()), ui)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.session.update(cx, |session, cx| session.interrupt(cx))
                }))
                .into_any_element()
        });
        let named = model.info.model.as_deref().map(model_label);
        Head {
            icon: icon(agent_icon_name(&descriptor.icon), ui.text_muted)
                .size(px(15.))
                .into_any_element(),
            title: session.title(),
            meta: std::iter::once(descriptor.name.clone())
                .chain(named)
                .collect(),
            mark,
            color,
            state: SharedString::from(words),
            totals: None,
            place,
            stop,
        }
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

/// A silent pause on the parent must not hide a child's waiting task.
fn mailbox_pause(
    session: &AgentSession,
    store: &AgentStore,
) -> Option<(String, PauseReason, usize)> {
    let own = session.cli_id()?;
    let id = if show_pause(
        store.mailbox_pause_reason(own),
        store.mailbox_queue_len(own),
    ) {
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

fn show_pause(reason: Option<PauseReason>, count: usize) -> bool {
    reason.is_some() && count > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_paused_queue_with_children_stays_silent() {
        let paused = Some(PauseReason::StoppedByUser);
        assert!(!show_pause(paused, 0));
        assert!(show_pause(paused, 1));
        assert!(!show_pause(None, 1));
    }
}

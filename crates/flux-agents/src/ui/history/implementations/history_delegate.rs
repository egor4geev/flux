use std::collections::HashSet;
use std::path::Path;

use flux_agent::SavedSession;
use flux_search::match_list;
use gpui::prelude::*;
use gpui::{AnyElement, Context, DismissEvent, Entity, MouseButton, SharedString, Window, div, px};

use crate::model::history::{haystack, now_seconds, seconds, shown_prompt, split_positions, when};
use crate::services::history::delete_session;
use crate::ui::history::{HistoryDelegate, RESELECT, branch_chip, resume};
use crate::{self as agents, AgentStore};
use flux_base::dialog::Dialog;
use flux_base::i18n::{tr, trf, trn};
use flux_base::icons::{IconName, icon};
use flux_base::picker::{Picker, PickerDelegate, highlighted_text};
use flux_base::theme::{self, Theme};
use flux_base::{agent_registry, components, keymap};

/// The popup's own key context: ⌘⌫ deletes the selected session (in the query field too — the
/// binding comes after the field's own ⌘⌫).
const CONTEXT: &str = "Picker ClaudeHistory";

impl HistoryDelegate {
    pub(in crate::ui::history) fn new(store: Entity<AgentStore>, open: HashSet<String>) -> Self {
        Self {
            store,
            open,
            sessions: None,
            matches: Vec::new(),
            query: String::new(),
            now: now_seconds(),
        }
    }

    pub(in crate::ui::history) fn set_sessions(&mut self, sessions: Vec<SavedSession>) {
        self.sessions = Some(sessions);
        self.refilter();
    }

    fn refilter(&mut self) {
        let haystacks: Vec<String> = self.sessions.iter().flatten().map(haystack).collect();
        self.matches = match_list(&self.query, &haystacks);
    }

    fn session(&self, index: usize) -> Option<&SavedSession> {
        let found = self.matches.get(index)?;
        self.sessions.as_ref()?.get(found.index)
    }
}

impl PickerDelegate for HistoryDelegate {
    fn placeholder(&self) -> SharedString {
        tr("Search sessions…").into()
    }

    fn match_count(&self) -> usize {
        self.matches.len()
    }

    fn update_matches(&mut self, query: &str, _: &mut Window, _: &mut Context<Picker<Self>>) {
        self.query = query.to_string();
        self.refilter();
    }

    fn confirm(&mut self, index: usize, window: &mut Window, cx: &mut Context<Picker<Self>>) {
        let Some(saved) = self.session(index).cloned() else {
            return;
        };
        resume(&self.store, &saved, window, cx);
        cx.emit(DismissEvent);
    }

    fn render_match(
        &mut self,
        index: usize,
        selected: bool,
        _: &mut Window,
        cx: &mut Context<Picker<Self>>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let (Some(found), Some(session)) = (self.matches.get(index), self.session(index)) else {
            return div().into_any_element();
        };
        let (title_positions, prompt_positions) = split_positions(session, &found.positions);
        let open = self.open.contains(&session.id);
        let prompt = shown_prompt(session).map(|prompt| {
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.dim)
                .child(highlighted_text(
                    prompt.to_string(),
                    &prompt_positions,
                    ui.match_text,
                ))
        });
        // Without a prompt of its own, the title takes the row (a long first prompt as a title).
        let alone = prompt.is_none();
        // The trash shows on the row under the mouse and on the selected one; under the mouse it
        // fades in (the button's id keeps the fade), moved to with the arrows it is there at once.
        let delete = components::icon_button(("history-delete", index), IconName::Trash, ui)
            .flex_none()
            .tooltip(components::tooltip(
                tr("Delete Session"),
                Some(keymap::shortcut("picker::DeleteSelected", "cmd-backspace").into()),
            ))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(
                cx.listener(move |picker, _, window, cx| picker.delegate.delete(index, window, cx)),
            )
            .when(!selected, |button| {
                button
                    .opacity(0.)
                    .group_hover("history-row", |style| style.opacity(1.))
            });
        let agent_glyph = agent_registry::descriptor(session.agent_id.as_str(), cx)
            .map(|desc| {
                div()
                    .flex_none()
                    .when(!(open || selected), |d| d.opacity(0.65))
                    .child(flux_base::icons::agent_brand_icon(&desc, 14., ui))
                    .into_any_element()
            })
            .unwrap_or_else(|| {
                icon(IconName::Agents, if open { ui.accent_text } else { ui.dim })
                    .size(px(14.))
                    .flex_none()
                    .into_any_element()
            });
        div()
            .group("history-row")
            .w_full()
            .min_w_0()
            .flex()
            .items_center()
            .gap_2()
            .child(agent_glyph)
            .child(
                div()
                    .min_w(px(96.))
                    .when(alone, |title| title.flex_1())
                    .when(!alone, |title| title.flex_shrink().max_w(px(360.)))
                    .truncate()
                    .text_color(ui.foreground)
                    .child(highlighted_text(
                        session.title.clone(),
                        &title_positions,
                        ui.match_text,
                    )),
            )
            .children(prompt)
            .children(open.then(|| components::badge(tr("already open"), ui.accent_text)))
            .children(
                session
                    .branch
                    .as_deref()
                    .map(|branch| branch_chip(branch, ui)),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.dim)
                    .child(when(self.now, seconds(session.modified))),
            )
            .child(delete)
            .into_any_element()
    }

    fn render_footer(&self, _: &mut Window, cx: &mut Context<Picker<Self>>) -> Option<AnyElement> {
        let ui = Theme::ui(cx);
        let text = match &self.sessions {
            None => tr("Reading the sessions…").to_string(),
            Some(sessions) => trn(sessions.len(), "{n} session", "{n} sessions"),
        };
        Some(
            div()
                .text_size(px(theme::TEXT_XS))
                .text_color(ui.dim)
                .child(text)
                .into_any_element(),
        )
    }

    fn empty_message(&self) -> SharedString {
        match &self.sessions {
            None => tr("Loading…").into(),
            Some(sessions) if sessions.is_empty() => tr("No saved sessions in this project").into(),
            Some(_) => tr("No matches").into(),
        }
    }

    fn confirm_label(&self) -> &'static str {
        tr("resume")
    }

    fn key_context(&self) -> &'static str {
        CONTEXT
    }

    fn delete_label(&self) -> Option<&'static str> {
        Some(tr("delete"))
    }

    /// Deletes a session after a question: its transcript and folder go to the Trash, an open one
    /// is closed first. The popup closes for the question and comes back on the same row.
    fn delete(&mut self, index: usize, window: &mut Window, cx: &mut Context<Picker<Self>>) {
        let Some(saved) = self.session(index).cloned() else {
            return;
        };
        // The session's own agent deletes it: the history lists every enabled agent's sessions,
        // and the store's factory is the default agent's.
        let Some(factory) = agent_registry::factory(saved.agent_id.as_str(), cx) else {
            return;
        };
        let session = self
            .store
            .read(cx)
            .sessions()
            .iter()
            .find(|session| session.read(cx).session_id() == Some(saved.id.as_str()));
        let session = session.cloned();
        let dialog = match &session {
            Some(_) => Dialog::warning(trf("The session “{0}” is open", &[&saved.title]))
                .message(tr("It closes, and its transcript goes to the Trash."))
                .danger(tr("Close and Delete"))
                .cancel(tr("Cancel")),
            None => Dialog::warning(trf("Delete the session “{0}”?", &[&saved.title]))
                .message(tr("Its transcript goes to the Trash."))
                .danger(tr("Delete"))
                .cancel(tr("Cancel")),
        };
        let answer = dialog.show(window, cx);
        let store = self.store.clone();
        let cwd = store
            .read(cx)
            .root()
            .map(Path::to_path_buf)
            .unwrap_or_default();
        let agent_settings = agent_registry::agent_settings(saved.agent_id.as_str(), cx);
        cx.spawn_in(window, async move |picker, cx| {
            let confirmed = answer.await == Some(0);
            if confirmed {
                if let Some(session) = &session {
                    store
                        .update(cx, |store, cx| store.close_session(session, cx))
                        .ok();
                }
                let id = saved.id.clone();
                let agent_id = saved.agent_id.clone();
                let trashed = cx
                    .background_spawn(async move {
                        delete_session(factory, agent_settings, cwd, agent_id, id)
                    })
                    .await;
                if let Err(error) = trashed {
                    let shown = cx.update(|window, cx| {
                        Dialog::warning(tr("Couldn't delete the session"))
                            .details(error.to_string())
                            .primary(tr("OK"))
                            .show(window, cx)
                    });
                    if let Ok(shown) = shown {
                        shown.await;
                    }
                } else {
                    store
                        .update(cx, |store, cx| {
                            store.forget_session(&saved.id, cx);
                        })
                        .ok();
                }
            }
            // Back to the history, on the row that took the deleted one's place: the popup read
            // again if the question left it open, otherwise opened anew.
            let refreshed = picker.update(cx, |picker, cx| {
                picker.delegate.open.remove(&saved.id);
                let history = store.update(cx, |store, cx| store.history(cx));
                cx.spawn(async move |picker, cx| {
                    let sessions = history.await;
                    picker
                        .update(cx, |picker, cx| {
                            picker.delegate.set_sessions(sessions);
                            picker.set_selected(index, cx);
                        })
                        .ok();
                })
                .detach();
            });
            if refreshed.is_err() {
                RESELECT.with(|reselect| reselect.set(Some(index)));
                cx.update(|window, cx| window.dispatch_action(Box::new(agents::ResumeSession), cx))
                    .ok();
            }
        })
        .detach();
    }
}

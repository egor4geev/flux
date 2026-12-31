use std::time::{Instant, SystemTime};

use flux_agent::{AgentDescriptor, SavedSession, Status};
use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, Entity, EntityId, FontWeight, Hsla, MouseButton,
    MouseDownEvent, Stateful, Window, canvas, div, px,
};

use crate::api::{AgentConsoleEvent, SessionRef};
use crate::history;
use crate::model::console::{
    AggregateStatus, ConsoleRowKind, ProjectedRow, RowKey, RowState, short_when,
};
use crate::session::AgentSession;
use crate::status::{self, Tone};
use crate::ui::blocks::{AnswerLook, answer_button, answer_row};
use crate::ui::console::implementations::agent_console::ROW_PADDING;
use crate::ui::console::{
    AgentConsole, DraggedConsoleSession, RowFace, Waiting, aggregate_badges, compact_answer,
    row_element_id,
};
use flux_base::agent_registry;
use flux_base::components::{self as ui, RADIUS_SM, RADIUS_XS};
use flux_base::i18n::tr;
use flux_base::icons::{IconName, agent_brand_icon, chevron, icon};
use flux_base::motion::{self, Leaving, TransitionExt};
use flux_base::theme::{self, Theme, UiColors};

/// The hover group of a row: its "…" shows under the pointer.
const ROW_GROUP: &str = "claude-console-row";

/// The agent's sign and the room it takes.
const SIGN: f32 = 17.;
pub(in crate::ui::console) const SIGN_ROOM: f32 = 22.;

pub(in crate::ui::console) const ROW_GAP: f32 = 6.;
/// What the "…" of a row takes at its right end.
const MORE_ROOM: f32 = 20. + ROW_GAP;

/// A subagent stands under its session.
const SUBAGENT_INDENT: f32 = 14.;

/// The sessions of a history stand under its line.
const HISTORY_INDENT: f32 = 12.;

impl AgentConsole {
    /// The highlight of a row: selected (focused or not), else hovered.
    pub(in crate::ui::console) fn row_fill(
        &self,
        key: &RowKey,
        focused: bool,
        ui: UiColors,
    ) -> Option<gpui::Hsla> {
        if self.selected.as_ref() == Some(key) {
            Some(if focused {
                ui.list_selected
            } else {
                ui.list_selected_inactive
            })
        } else if self.hovered.as_ref() == Some(key) {
            Some(ui.hover)
        } else {
            None
        }
    }

    /// The common part of every row of a session: selection, hover, click (open), right click
    /// (menu), and the drag of a session that isn't a subagent's.
    fn row_shell(
        &self,
        row: &ProjectedRow,
        focused: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let key = row.key.clone();
        let item = row.item.clone();
        let drag_payload = drag_payload_for(row, cx);
        let shell = self
            .highlighted(&row.key, focused, ui, cx)
            .group(ROW_GROUP)
            .on_click(cx.listener(move |_, event: &ClickEvent, _, cx| {
                if let Some(item) = &item {
                    cx.emit(if event.click_count() >= 2 {
                        AgentConsoleEvent::Open(item.clone())
                    } else {
                        AgentConsoleEvent::Show(item.clone())
                    });
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.selected = Some(key.clone());
                    this.open_row_menu(event.position, window, cx);
                }),
            );
        match drag_payload {
            Some(payload) => {
                shell.on_drag(payload, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
            }
            None => shell,
        }
    }

    /// A row of the list — a session's, a folder's, a history's: its highlight, the pointer over
    /// it, the selection by a press; the selected one comes into sight when asked.
    pub(in crate::ui::console) fn highlighted(
        &self,
        key: &RowKey,
        focused: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let selected = self.selected.as_ref() == Some(key);
        let fill = self
            .row_fill(key, focused, ui)
            .unwrap_or(gpui::transparent_black());
        let (hover_key, down_key) = (key.clone(), key.clone());
        div()
            .id(row_element_id(key))
            .relative()
            .rounded(px(RADIUS_SM))
            .cursor_pointer()
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(RADIUS_SM))
                    .with_transition(
                        if selected {
                            "claude-console-selected"
                        } else {
                            "claude-console-fill"
                        },
                        fill,
                        motion::FADE,
                        |layer, fill| layer.bg(fill),
                    ),
            )
            .when(selected && self.scroll_to_selected.get(), |row| {
                row.child(self.scroll_into_sight())
            })
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                if *hovered {
                    this.hovered = Some(hover_key.clone());
                } else if this.hovered.as_ref() == Some(&hover_key) {
                    this.hovered = None;
                }
                cx.notify();
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                    this.selected = Some(down_key.clone());
                    window.focus(&this.focus_handle);
                    cx.notify();
                }),
            )
    }

    /// Laid over the selected row: scrolls the list by what of the row is out of sight.
    fn scroll_into_sight(&self) -> impl IntoElement + use<> {
        let (asked, scroll) = (self.scroll_to_selected.clone(), self.scroll.clone());
        canvas(
            move |bounds, window, _| {
                if !asked.take() {
                    return;
                }
                let view = scroll.bounds();
                let above = view.top() - bounds.top();
                let below = bounds.bottom() - view.bottom();
                let by = if above > px(0.) {
                    above
                } else if below > px(0.) {
                    -below
                } else {
                    return;
                };
                let mut offset = scroll.offset();
                offset.y += by;
                scroll.set_offset(offset);
                window.request_animation_frame();
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }

    /// An active session or subagent: the agent's sign, the title and what happens in it; under
    /// them, while it waits, the answers.
    pub(in crate::ui::console) fn render_session(
        &mut self,
        index: usize,
        row: &ProjectedRow,
        focused: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let Some(item) = row.item.clone() else {
            return div().into_any_element();
        };
        let subagent = matches!(row.kind, ConsoleRowKind::Subagent { .. });
        let face = self.face_of(&item, cx);
        let SessionRef::Live(session) = &item else {
            let head = self.render_head(index, row, &face, 1., 1, ui, cx);
            return self
                .row_shell(row, focused, ui, cx)
                .when(subagent, |row| row.ml(px(SUBAGENT_INDENT)))
                .child(head)
                .into_any_element();
        };
        let id = session.entity_id();
        let (waits, done, finished) = {
            let store = self.store.read(cx);
            let model = session.read(cx).model();
            // A turn that failed has changes to look at too.
            let idle = matches!(model.status, Status::Draft | Status::Idle);
            (
                !model.pending.is_empty(),
                idle && store.is_unseen(id) && !model.changed_files.is_empty(),
                store.finished_at(id),
            )
        };
        // A new tone fades in (`motion::FADE`): the phrase in it, or the question.
        let fade = self
            .note_tone(id, face.state.tone)
            .map_or(1., |since| motion::animate(since, motion::FADE, window));
        let indent = if subagent { SUBAGENT_INDENT } else { 0. };
        let card = self.render_waiting(index, session, indent, window, ui, cx);
        let live = self.render_live(session, &row.kind, indent, window, ui, cx);
        // A question is answered here: it reads whole.
        let asks = self.quick_question(session, cx).is_some();
        let runs = self.quick_permission(session, cx).is_some_and(|it| it.runs);
        let lines = match (asks, runs) {
            (true, _) => 4,
            (_, true) => 2,
            _ => 1,
        };
        let head = self.render_head(index, row, &face, fade, lines, ui, cx);
        let actions = done.then(|| self.render_done_actions(index, session, ui, cx));
        self.row_shell(row, focused, ui, cx)
            .when(subagent, |row| row.ml(px(SUBAGENT_INDENT)))
            // No tooltip on a waiting session: its question is in the row, and a tooltip would
            // cover the answers. Over the strips it would stand beside those of their buttons.
            .map(|shell| match (waits, &live) {
                (true, _) => shell.child(head),
                (false, None) => shell
                    .tooltip(status::tooltip(session.clone(), finished, false))
                    .child(head),
                (false, Some(_)) => shell.child(
                    head.id(("claude-console-head", index))
                        .tooltip(status::tooltip(session.clone(), finished, false)),
                ),
            })
            .children(card.into_iter().chain(actions).map(|below| {
                div()
                    .pl(px(ROW_PADDING + SIGN_ROOM + ROW_GAP))
                    .pr(px(ROW_PADDING))
                    .pb(px(9.))
                    .child(below)
            }))
            .children(live)
            .into_any_element()
    }

    fn face_of(&self, item: &SessionRef, cx: &App) -> RowFace {
        let now = SystemTime::now();
        match item {
            SessionRef::Saved(saved) => RowFace {
                title: flux_base::markdown::plain_title(&saved.title).into(),
                agent: agent_registry::descriptor(saved.agent_id.as_str(), cx),
                state: RowState::idle(Some(saved.modified), now),
                locked: false,
            },
            SessionRef::Live(session) => {
                let store = self.store.read(cx);
                let id = session.entity_id();
                let read = session.read(cx);
                let mut state = RowState::live(
                    read.model(),
                    &read.descriptor().name,
                    store.finished_at(id).filter(|_| store.is_unseen(id)),
                    read.has_history(),
                    store.last_worked(session, cx),
                    now,
                );
                if let Some(quick) = self.quick_question(session, cx) {
                    state.text = question_line(&quick);
                }
                RowFace {
                    title: if read.is_draft() {
                        tr("New chat").into()
                    } else {
                        read.title()
                    },
                    agent: Some(read.descriptor().clone()),
                    state,
                    locked: read.blocked_call().is_some(),
                }
            }
        }
    }

    /// The two lines of a session, with the sign of its agent before them.
    #[allow(clippy::too_many_arguments)]
    fn render_head(
        &self,
        index: usize,
        row: &ProjectedRow,
        face: &RowFace,
        fade: f32,
        lines: usize,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let (fold, parent) = match &row.kind {
            ConsoleRowKind::Session {
                subagent_count,
                subagents_collapsed,
                subagent_aggregate,
                parent_key: Some(key),
                ..
            } if *subagent_count > 0 => (
                Some(self.render_fold(index, key, *subagents_collapsed, ui, cx)),
                subagents_collapsed.then_some((key.as_str(), subagent_aggregate)),
            ),
            _ => (None, None),
        };
        let orphan_of = match &row.kind {
            ConsoleRowKind::Session { parent_title, .. } => parent_title.clone(),
            _ => None,
        };
        let subagent = matches!(row.kind, ConsoleRowKind::Subagent { .. });
        let state = (!face.state.text.is_empty()).then(|| {
            // What is asked has the room under the row's "…" too.
            state_line(&face.state, fade, lines, ui).when(lines > 1 && parent.is_none(), |line| {
                line.mr(px(-MORE_ROOM))
            })
        });
        div()
            .relative()
            .flex()
            .items_start()
            .gap(px(ROW_GAP))
            .px(px(ROW_PADDING))
            // 9 with the spacious rows, 5 with the compact ones.
            .py(px((ui::metrics(cx).row - 12.) / 2.))
            .children(fold)
            .when(subagent, |head| {
                head.child(
                    div()
                        .flex_none()
                        .h(px(34.))
                        .flex()
                        .items_center()
                        .child(icon(IconName::CornerDownRight, ui.dim).size(px(12.))),
                )
            })
            .child(
                div()
                    .flex_none()
                    .w(px(SIGN_ROOM))
                    .h(px(19.))
                    .flex()
                    .items_center()
                    .child(sign(face.agent.as_ref(), SIGN, ui)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(title_line(index, face, ui))
                    .children(state)
                    .children(orphan_of.map(|parent| parent_line(parent, ui))),
            )
            .children(parent.and_then(|(key, aggregate)| subagent_badges(aggregate, key, ui)))
            .child(self.render_more(index, &row.key, ui, cx))
    }

    /// The chevron of a session with subagents.
    fn render_fold(
        &self,
        index: usize,
        parent_key: &str,
        collapsed: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let key = parent_key.to_string();
        div()
            .id(("claude-console-subagents", index))
            .flex_none()
            .ml(px(-5.))
            .h(px(34.))
            .w(px(14.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(RADIUS_XS))
            .hover(move |style| style.bg(ui.hover))
            .tooltip(ui::tooltip(tr("Toggle subagents"), None))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                if !this.collapsed_parents.remove(&key) {
                    this.collapsed_parents.insert(key.clone());
                }
                cx.notify();
            }))
            .child(chevron(if collapsed { 0. } else { 1. }, ui.text_muted).size(px(12.)))
    }

    /// "…" at the end of a row under the pointer: its menu.
    fn render_more(
        &self,
        index: usize,
        key: &RowKey,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let key = key.clone();
        more_button(("claude-console-more", index), ui)
            .opacity(0.)
            .group_hover(ROW_GROUP, |style| style.opacity(1.))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.selected = Some(key.clone());
                    this.open_row_menu(event.position, window, cx);
                }),
            )
            .on_click(|_, _, cx| cx.stop_propagation())
    }

    /// Under a session that finished out of sight with files changed.
    fn render_done_actions(
        &self,
        index: usize,
        session: &Entity<AgentSession>,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (review, rollback) = (session.clone(), session.clone());
        let can_rollback = session.read(cx).capabilities().file_rollback;
        let button = |id: &'static str, label: &'static str| {
            compact_answer(answer_button((id, index), label, AnswerLook::Plain, ui))
        };
        answer_row()
            .gap(px(6.))
            .child(
                button("claude-console-review", tr("Review")).on_click(cx.listener(
                    move |_, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        cx.emit(AgentConsoleEvent::Review(review.clone()))
                    },
                )),
            )
            .when(can_rollback, |row| {
                row.child(
                    button("claude-console-rollback", tr("Rollback")).on_click(cx.listener(
                        move |_, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            cx.emit(AgentConsoleEvent::Rollback(rollback.clone()))
                        },
                    )),
                )
            })
            .into_any_element()
    }

    /// The tone of a live session's phrase this frame, and when it changed — the first time it
    /// simply shows.
    fn note_tone(&mut self, id: EntityId, tone: Tone) -> Option<Instant> {
        match self.tones.get_mut(&id) {
            Some((before, since)) => {
                if *before != tone {
                    *before = tone;
                    *since = motion::enabled().then(Instant::now);
                }
                *since
            }
            None => {
                self.tones.insert(id, (tone, None));
                None
            }
        }
    }

    /// What a live session shows open under it this frame (`None` — nothing): a card that has gone
    /// leaves, collapsing; a new one takes the place of one leaving.
    pub(in crate::ui::console) fn note_waiting(
        &mut self,
        id: EntityId,
        now: Option<(String, Waiting)>,
    ) {
        let waits = now.is_some();
        let before = match now {
            Some(now) => self.waiting.insert(id, now),
            None => self.waiting.remove(&id),
        };
        if waits {
            self.answered.remove(&id);
        } else if let Some((_, card)) = before
            && motion::enabled()
        {
            self.answered.insert(id, Leaving::new(card));
        }
        if self.answered.get(&id).is_some_and(Leaving::done) {
            self.answered.remove(&id);
        }
    }

    /// A session of a history, one line: the agent, the title and when it was active.
    pub(in crate::ui::console) fn render_saved(
        &self,
        index: usize,
        row: &ProjectedRow,
        focused: bool,
        now: i64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let Some(SessionRef::Saved(saved)) = &row.item else {
            return div().into_any_element();
        };
        let SavedSession {
            title,
            agent_id,
            modified,
            ..
        } = saved;
        let agent = agent_registry::descriptor(agent_id.as_str(), cx);
        let (fold, subagent) = match &row.kind {
            ConsoleRowKind::Session {
                subagent_count,
                subagents_collapsed,
                parent_key: Some(key),
                ..
            } if *subagent_count > 0 => (
                Some(self.render_fold(index, key, *subagents_collapsed, ui, cx)),
                false,
            ),
            ConsoleRowKind::Subagent { .. } => (None, true),
            _ => (None, false),
        };
        let indent = HISTORY_INDENT + if subagent { SUBAGENT_INDENT } else { 0. };
        self.row_shell(row, focused, ui, cx)
            .h(px(ui::metrics(cx).row))
            .ml(px(indent))
            .px(px(ROW_PADDING))
            .flex()
            .items_center()
            .gap(px(ROW_GAP))
            .children(fold)
            .when(subagent, |row| {
                row.child(icon(IconName::CornerDownRight, ui.dim).size(px(12.)))
            })
            .child(div().opacity(0.8).child(sign(agent.as_ref(), 14., ui)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(theme::TEXT_SM + 0.5))
                    .text_color(ui.text_soft)
                    .child(title.clone()),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.text_muted)
                    .child(short_when(now, history::seconds(*modified))),
            )
            .into_any_element()
    }
}

/// The line of a waiting question, "2/3 · Asks: …" when there are several.
fn question_line(quick: &crate::model::console::QuickQuestion) -> String {
    let text = flux_base::i18n::trf("Asks: {0}", &[&quick.current().question]);
    match quick.questions.len() {
        1 => text,
        count => format!("{}/{count} · {text}", quick.step + 1),
    }
}

/// The agent's own sign, dim agents' one for an agent that is gone.
fn sign(agent: Option<&AgentDescriptor>, size: f32, ui: UiColors) -> AnyElement {
    match agent {
        Some(agent) => agent_brand_icon(agent, size, ui).into_any_element(),
        None => icon(IconName::Agents, ui.dim)
            .size(px(size))
            .into_any_element(),
    }
}

/// A subagent's row without its session above it (closed, archived): whose it is.
fn parent_line(parent: String, ui: UiColors) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(5.))
        .text_size(px(theme::TEXT_XS))
        .text_color(ui.text_muted)
        .child(icon(IconName::CornerDownRight, ui.dim).size(px(11.)))
        .child(div().min_w_0().truncate().child(parent))
}

fn subagent_badges(aggregate: &AggregateStatus, key: &str, ui: UiColors) -> Option<AnyElement> {
    aggregate_badges(aggregate, "subagents", key, ui)
}

/// "…" of a row, a folder.
pub(in crate::ui::console) fn more_button(
    id: impl Into<gpui::ElementId>,
    ui: UiColors,
) -> Stateful<Div> {
    small_button(id, IconName::More, ui)
}

/// A button inside a row: smaller than the header's.
pub(in crate::ui::console) fn small_button(
    id: impl Into<gpui::ElementId>,
    name: IconName,
    ui: UiColors,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .size(px(20.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS_XS))
        .cursor_pointer()
        .hover(move |style| style.bg(ui.pressed))
        .child(icon(name, ui.text_muted).size(px(14.)))
}

fn tone_color(tone: Tone, ui: UiColors) -> Hsla {
    match tone {
        Tone::Accent => ui.accent_text,
        Tone::Warning => ui.warning,
        Tone::Success => ui.success,
        Tone::Error => ui.error,
        Tone::Muted => ui.text_muted,
    }
}

fn drag_payload_for(row: &ProjectedRow, cx: &App) -> Option<DraggedConsoleSession> {
    let (ConsoleRowKind::Session { folder_id, .. }, Some(target)) = (&row.kind, &row.item) else {
        return None;
    };
    let (title, agent_id) = match target {
        SessionRef::Live(session) => {
            let s = session.read(cx);
            (s.title(), s.agent_id().as_str().to_string())
        }
        SessionRef::Saved(saved) => (
            flux_base::markdown::plain_title(&saved.title).into(),
            saved.agent_id.as_str().to_string(),
        ),
    };
    Some(DraggedConsoleSession {
        target: target.clone(),
        title,
        agent_id,
        source_folder_id: folder_id.clone(),
    })
}

/// What happens in a session: `lines` long at most, `fade` of the way into its new tone.
fn state_line(state: &RowState, fade: f32, lines: usize, ui: UiColors) -> Div {
    let tone = tone_color(state.tone, ui);
    div()
        .flex()
        .items_start()
        .gap(px(5.))
        .text_size(px(theme::TEXT_SM))
        .line_height(px(17.))
        .text_color(tone)
        .when(fade < 1., |line| line.opacity(fade))
        .child(
            div()
                .flex_none()
                .h(px(17.))
                .flex()
                .items_center()
                .child(icon(state.icon, tone).size(px(13.))),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .map(|text| match lines {
                    1 => text.truncate(),
                    lines => text.line_clamp(lines).text_ellipsis(),
                })
                .child(state.text.clone()),
        )
}

/// The session's title, with a lock before it while its chat is closed to running.
fn title_line(index: usize, face: &RowFace, ui: UiColors) -> Div {
    let lock = face.locked.then(|| {
        div()
            .id(("claude-console-lock", index))
            .flex_none()
            .child(icon(IconName::Lock, ui.warning).size(px(12.)))
            .tooltip(ui::tooltip(
                tr("There is text from outside in the chat: running is blocked"),
                None,
            ))
    });
    div()
        .w_full()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(5.))
        .children(lock)
        .child(
            div()
                .min_w_0()
                .truncate()
                .line_height(px(19.))
                .text_size(px(theme::TEXT_MD))
                .font_weight(FontWeight::MEDIUM)
                .text_color(ui.foreground)
                .child(face.title.clone()),
        )
}

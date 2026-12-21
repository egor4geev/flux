use std::time::SystemTime;

use flux_agent::PendingKind;
use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt, AnyElement, ClickEvent, Context, Entity, MouseButton, SharedString,
    Window, div, px,
};

use crate::api::SessionRef;
use crate::history;
use crate::model::console::{
    AggregateStatus, ConsoleRowKind, ProjectedRow, short_when, worked_ago,
};
use crate::session::AgentSession;
use crate::status::{self, GlanceState, Tone};
use crate::ui::console::implementations::agent_console::{
    OPEN_HEIGHT, ROW_PADDING, row_base_inset,
};
use crate::ui::console::implementations::folders_ui::FOLDER_INDENT;
use crate::ui::console::{AgentConsole, Waiting, aggregate_badges, hollow_dot};
use flux_base::agent_registry;
use flux_base::components::{self as ui, RADIUS_SM};
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::motion;
use flux_base::theme::{self, Theme, UiColors};

/// Additional indentation of level-2 subagents beneath their parent session.
pub(in crate::ui::console) const SUBAGENT_INDENT: f32 = 16.;

impl AgentConsole {
    pub(in crate::ui::console) fn toggle_parent_subagents(
        &mut self,
        parent_key: &str,
        cx: &mut Context<Self>,
    ) {
        if !self.collapsed_parents.remove(parent_key) {
            self.collapsed_parents.insert(parent_key.to_string());
        }
        cx.notify();
    }

    /// Extracts folder indentation, context tags, and subagent disclosure chip for a level-1
    /// session row.
    pub(in crate::ui::console) fn session_meta_elements(
        &self,
        index: usize,
        row: &ProjectedRow,
        include_folder_tag: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> (bool, Option<AnyElement>, Option<AnyElement>) {
        let ConsoleRowKind::Session {
            in_folder,
            folder_name,
            parent_title,
            subagent_count,
            subagents_collapsed,
            subagent_aggregate,
            parent_key,
            ..
        } = &row.kind
        else {
            return (false, None, None);
        };
        let chip = (*subagent_count > 0)
            .then(|| {
                parent_key.as_deref().map(|pk| {
                    self.render_subagent_chip(
                        index,
                        pk,
                        *subagent_count,
                        *subagents_collapsed,
                        subagent_aggregate,
                        ui,
                        cx,
                    )
                })
            })
            .flatten();
        let tags = self.render_context_tags(
            include_folder_tag
                .then_some(folder_name.as_deref())
                .flatten(),
            parent_title.as_deref(),
            ui,
        );
        (*in_folder, tags, chip)
    }

    /// Clickable disclosure chip (`▾ ↳ 2`) on any level-1 session row that has subagents, plus
    /// bubbled aggregate status badges when collapsed.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::ui::console) fn render_subagent_chip(
        &self,
        index: usize,
        parent_key: &str,
        count: usize,
        collapsed: bool,
        aggregate: &AggregateStatus,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let toggle_key = parent_key.to_string();
        let prefix = format!("sub-{index}");
        let badges = collapsed
            .then(|| aggregate_badges(aggregate, &prefix, parent_key, ui))
            .flatten();
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap_1()
            .child(
                div()
                    .id(("claude-console-subagents", index))
                    .h(px(20.))
                    .px(px(5.))
                    .rounded(px(RADIUS_SM))
                    .bg(UiColors::tint(ui.foreground, 0.05))
                    .hover(move |s| s.bg(ui.hover))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap(px(3.))
                    .tooltip(ui::tooltip(tr("Toggle subagents"), None))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.toggle_parent_subagents(&toggle_key, cx);
                    }))
                    .child(
                        flux_base::icons::chevron(if collapsed { 0. } else { 1. }, ui.dim)
                            .size(px(10.)),
                    )
                    .child(icon(IconName::CornerDownRight, ui.dim).size(px(11.)))
                    .child(
                        div()
                            .text_size(px(theme::TEXT_XS))
                            .text_color(ui.text_muted)
                            .child(count.to_string()),
                    ),
            )
            .children(badges)
            .into_any_element()
    }

    /// Renders compact folder and/or parent badges for `All` search rows and orphaned subagents.
    pub(in crate::ui::console) fn render_context_tags(
        &self,
        folder_name: Option<&str>,
        parent_title: Option<&str>,
        ui: UiColors,
    ) -> Option<AnyElement> {
        if folder_name.is_none() && parent_title.is_none() {
            return None;
        }
        let pill = |glyph: IconName, glyph_color, text: &str, max_w: f32| {
            div()
                .max_w(px(max_w))
                .h(px(18.))
                .px(px(5.))
                .rounded(px(RADIUS_SM))
                .bg(UiColors::tint(ui.foreground, 0.05))
                .flex()
                .items_center()
                .gap(px(3.))
                .child(icon(glyph, glyph_color).size(px(10.)))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(theme::TEXT_XS))
                        .text_color(ui.dim)
                        .child(text.to_string()),
                )
        };
        Some(
            div()
                .flex()
                .items_center()
                .flex_wrap()
                .gap_1()
                .children(folder_name.map(|name| pill(IconName::Folder, ui.folder, name, 110.)))
                .children(
                    parent_title
                        .map(|parent| pill(IconName::CornerDownRight, ui.dim, parent, 130.)),
                )
                .into_any_element(),
        )
    }

    /// Renders a level-2 nested subagent row (`↳`) indented under its parent with a subtle left
    /// guide rail.
    pub(in crate::ui::console) fn render_subagent_row(
        &mut self,
        index: usize,
        row: &ProjectedRow,
        focused: bool,
        now_secs: i64,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ConsoleRowKind::Subagent {
            in_folder,
            is_active,
            ..
        } = &row.kind
        else {
            return div().into_any_element();
        };
        let ui = Theme::ui(cx);
        let indent = row_base_inset(row.key.section)
            + if *in_folder { FOLDER_INDENT } else { 0. }
            + SUBAGENT_INDENT;
        let inner = if *is_active {
            self.render_active_subagent(index, row, focused, indent, window, cx)
        } else {
            self.render_saved_subagent(row, focused, indent, now_secs, ui, cx)
        };
        div()
            .relative()
            .child(
                div()
                    .absolute()
                    .left(px(indent - 6.))
                    .top_0()
                    .bottom_0()
                    .w(px(1.))
                    .bg(ui.divider),
            )
            .child(inner)
            .into_any_element()
    }

    fn render_saved_subagent(
        &self,
        row: &ProjectedRow,
        focused: bool,
        indent: f32,
        now_secs: i64,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(SessionRef::Saved(saved)) = &row.item else {
            return div().into_any_element();
        };
        let agent_glyph = agent_registry::descriptor(saved.agent_id.as_str(), cx)
            .map(|desc| flux_base::icons::agent_brand_icon(&desc, 11., ui))
            .unwrap_or_else(|| {
                icon(IconName::Agents, ui.dim)
                    .size(px(11.))
                    .into_any_element()
            });
        self.row_shell(row, focused, indent, ui, cx)
            .h(px(26.))
            .pl(px(ROW_PADDING - 4.))
            .pr(px(ROW_PADDING - 2.))
            .flex()
            .items_center()
            .gap_1p5()
            .child(icon(IconName::CornerDownRight, ui.dim).size(px(12.)))
            .child(agent_glyph)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .child(saved.title.clone()),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.dim)
                    .child(short_when(now_secs, history::seconds(saved.modified))),
            )
            .into_any_element()
    }

    fn render_active_subagent(
        &mut self,
        index: usize,
        row: &ProjectedRow,
        focused: bool,
        indent: f32,
        _window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let Some(item) = row.item.clone() else {
            return div().into_any_element();
        };
        match item {
            SessionRef::Saved(saved) => {
                let badge = agent_registry::descriptor(saved.agent_id.as_str(), cx)
                    .map(|desc| flux_base::icons::agent_brand_icon(&desc, 12., ui));
                self.row_shell(row, focused, indent, ui, cx)
                    .py(px(7.))
                    .pl(px(ROW_PADDING - 4.))
                    .pr(px(ROW_PADDING - 2.))
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .child(icon(IconName::CornerDownRight, ui.dim).size(px(12.)))
                    .child(hollow_dot(ui))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(theme::TEXT_SM + 0.5))
                            .text_color(ui.text_muted)
                            .child(saved.title),
                    )
                    .children(badge)
                    .into_any_element()
            }
            SessionRef::Live(session) => {
                self.render_live_subagent(index, row, &session, focused, indent, ui, cx)
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_live_subagent(
        &mut self,
        index: usize,
        row: &ProjectedRow,
        session: &Entity<AgentSession>,
        focused: bool,
        indent: f32,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let store = self.store.read(cx);
        let finished = store.finished_at(session.entity_id());
        let unseen = store.is_unseen(session.entity_id());
        let last_worked = store.last_worked(session, cx);
        let read = session.read(cx);
        let desc = read.descriptor().clone();
        let model = read.model();
        let glance = status::glance(model);
        let phrase = live_subagent_phrase(
            model,
            &desc.name,
            read.has_history(),
            finished,
            unseen,
            last_worked,
            &glance,
        );
        let done = glance.state == GlanceState::Idle && unseen;
        let waiting = !model.pending.is_empty();
        let title_text = read.title();
        let id = session.entity_id();
        let quick = self.quick_question(session, cx);
        let waiting_card = self.subagent_waiting_card(index, session, ui, cx);
        let phrase_line = subagent_phrase_line(
            quick.as_ref().map(|q| q.current().question.as_str()),
            glance.state == GlanceState::Working,
            phrase.text,
            tone_color(phrase.tone, ui),
            ui,
        );
        let main = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(3.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(theme::TEXT_SM + 0.5))
                            .text_color(ui.foreground)
                            .child(title_text),
                    )
                    .child(flux_base::icons::agent_brand_icon(&desc, 12., ui)),
            )
            .child(phrase_line)
            .children(waiting_card);
        self.row_shell(row, focused, indent, ui, cx)
            .py(px(7.))
            .pl(px(ROW_PADDING - 4.))
            .pr(px(ROW_PADDING - 2.))
            .flex()
            .gap_1p5()
            .when(waiting, |shell| {
                shell
                    .border_1()
                    .border_color(UiColors::tint(ui.warning, 0.35))
                    .bg(UiColors::tint(ui.warning, 0.05))
            })
            .when(!waiting, |shell| {
                shell.tooltip(status::tooltip(session.clone(), finished, false))
            })
            .child(
                div()
                    .flex_none()
                    .h(px(18.))
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(icon(IconName::CornerDownRight, ui.dim).size(px(12.)))
                    .child(status::dot(
                        &glance,
                        done,
                        SharedString::from(format!(
                            "claude-console-sub-dot-{index}-{}",
                            id.as_u64()
                        )),
                        ui,
                    )),
            )
            .child(main)
            .into_any_element()
    }

    fn subagent_waiting_card(
        &mut self,
        index: usize,
        session: &Entity<AgentSession>,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let model = session.read(cx).model();
        let request = model.pending.first().map(|p| p.id.clone());
        let plan = model
            .pending
            .first()
            .is_some_and(|p| matches!(p.kind, PendingKind::Plan { .. }));
        let quick = self.quick_question(session, cx);
        let perm = self.quick_permission(session, cx);
        let current = request.clone().and_then(|req| match (&quick, &perm, plan) {
            (Some(q), _, _) => Some((req, Waiting::Question(q.clone()))),
            (None, Some(p), _) => Some((req, Waiting::Permission(p.clone()))),
            (None, None, true) => Some((req, Waiting::Plan)),
            _ => None,
        });
        self.note_waiting(session.entity_id(), current);
        let extra = if let Some(q) = quick {
            Some(
                self.render_options(index, session, &q, ui, cx)
                    .into_any_element(),
            )
        } else if let Some(p) = perm {
            Some(
                self.render_permission(index, session, &p, ui, cx)
                    .into_any_element(),
            )
        } else if plan {
            Some(self.render_plan(index, session, ui, cx))
        } else {
            None
        };
        let (extra, request) = (extra?, request?);
        let content = div().overflow_hidden().child(extra);
        Some(if motion::enabled() {
            let curve = motion::SMOOTH;
            content
                .with_animation(
                    SharedString::from(format!("claude-console-sub-open-{index}-{request}")),
                    Animation::new(curve.duration()).with_easing(move |t| curve.ease(t)),
                    |content, delta| {
                        content
                            .max_h(px(OPEN_HEIGHT * delta))
                            .opacity(delta.min(1.))
                    },
                )
                .into_any_element()
        } else {
            content.into_any_element()
        })
    }
}

/// Combines optional context tags (folder/parent pills) and a subagent disclosure chip into a
/// single compact horizontal row below the session's status line.
pub(in crate::ui::console) fn combine_meta_row(
    tags: Option<AnyElement>,
    chip: Option<AnyElement>,
) -> Option<AnyElement> {
    if tags.is_none() && chip.is_none() {
        return None;
    }
    Some(
        div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap_1()
            .children(tags)
            .children(chip)
            .into_any_element(),
    )
}

fn live_subagent_phrase(
    model: &flux_agent::Session,
    agent_name: &str,
    has_history: bool,
    finished: Option<std::time::Instant>,
    unseen: bool,
    last_worked: Option<SystemTime>,
    glance: &crate::model::status::Glance,
) -> crate::model::status::Phrase {
    let mut phrase = status::phrase_for(model, agent_name, finished.filter(|_| unseen));
    if !has_history && glance.state == GlanceState::Idle && !(finished.is_some() && unseen) {
        phrase.text.clear();
    }
    if phrase.text.is_empty() {
        phrase.text = last_worked
            .map(|at| worked_ago(at, SystemTime::now()))
            .unwrap_or_default();
    }
    phrase
}

fn tone_color(tone: Tone, ui: UiColors) -> gpui::Hsla {
    match tone {
        Tone::Accent => ui.accent_text,
        Tone::Warning => ui.warning,
        Tone::Success => ui.success,
        Tone::Error => ui.error,
        Tone::Muted => ui.text_muted,
    }
}

fn subagent_phrase_line(
    question: Option<&str>,
    working: bool,
    phrase: String,
    tone: gpui::Hsla,
    ui: UiColors,
) -> AnyElement {
    if let Some(q) = question {
        div()
            .text_size(px(theme::TEXT_XS + 0.5))
            .text_color(tone)
            .line_clamp(2)
            .child(trf("Asks: {0}", &[&q]))
            .into_any_element()
    } else if working && !phrase.is_empty() {
        div()
            .flex()
            .child(
                div()
                    .max_w_full()
                    .truncate()
                    .px(px(6.))
                    .py(px(1.))
                    .rounded(px(RADIUS_SM))
                    .bg(ui.accent_soft)
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.accent_text)
                    .child(phrase),
            )
            .into_any_element()
    } else {
        div()
            .truncate()
            .text_size(px(theme::TEXT_XS + 0.5))
            .text_color(tone)
            .child(phrase)
            .into_any_element()
    }
}

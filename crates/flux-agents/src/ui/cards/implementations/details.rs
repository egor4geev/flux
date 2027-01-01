use std::path::Path;

use flux_agent::session::{Pending, PendingKind, Question};
use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, FontWeight, Hsla, SharedString, div, px};

use crate::chat::{AgentChat, AgentChatEvent};
use crate::model::cards::{line_counts, request_title_for, short_path, tool_details, visible};
use crate::ui::blocks::{ask_head, code_line};
use crate::ui::cards::PREVIEW_MAX_HEIGHT;
use flux_base::components as ui;
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, UiColors};

pub(in crate::ui::cards) const NOTE_MAX_HEIGHT: f32 = 84.;

/// The sign of a question and its color.
pub(in crate::ui::cards) fn question_mark(kind: &PendingKind, ui: UiColors) -> (IconName, Hsla) {
    match kind {
        PendingKind::Plan { .. } => (IconName::Plan, ui.accent),
        PendingKind::Questions(_) => (IconName::Question, ui.accent),
        PendingKind::Tool | PendingKind::Edit(_) => (IconName::Shield, ui.warning),
    }
}

/// Who asks and what about; an edit's counts and Open Diff.
#[allow(clippy::too_many_arguments)]
pub(in crate::ui::cards) fn render_header(
    pending: &Pending,
    agent_name: &str,
    mode: &str,
    step: usize,
    cwd: &Path,
    ui: UiColors,
    cx: &mut Context<AgentChat>,
) -> AnyElement {
    let (glyph, color) = question_mark(&pending.kind, ui);
    let title = request_title_for(pending, agent_name);
    if let PendingKind::Questions(questions) = &pending.kind {
        return render_question_header(questions, step, title, pending.from_agent, ui);
    }
    let meta = match &pending.kind {
        PendingKind::Plan { .. } => Some(tr("waiting for approval").to_string()),
        PendingKind::Questions(_) => None,
        PendingKind::Edit(proposal) => proposal
            .path
            .parent()
            .map(|dir| short_path(&dir.to_string_lossy(), cwd))
            .filter(|dir| dir != "."),
        PendingKind::Tool => Some(trf("{0} · the “{1}” mode", &[&agent_name, &mode])),
    };
    let proposed = match &pending.kind {
        PendingKind::Edit(proposal) => proposal.proposed.as_ref().ok().map(|text| {
            let (added, removed) = line_counts(proposal.original.as_deref().unwrap_or(""), text);
            (added, removed)
        }),
        _ => None,
    };
    let open_diff = proposed.is_some().then(|| {
        let id = pending.id.clone();
        ui::icon_button(
            SharedString::from(format!("claude-open-diff-{id}")),
            IconName::Diff,
            ui,
        )
        .tooltip(ui::tooltip(tr("Open Diff"), None))
        .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
            cx.emit(AgentChatEvent::OpenProposal(id.clone()))
        }))
    });
    let count = |sign: &str, count: usize, color| {
        (count > 0).then(|| div().text_color(color).child(format!("{sign}{count}")))
    };
    let counts = proposed.map(|(added, removed)| {
        div()
            .flex_none()
            .flex()
            .gap(px(5.))
            .text_size(px(theme::TEXT_SM))
            .children(count("+", added, ui.diff_added))
            .children(count("−", removed, ui.diff_deleted))
    });
    div()
        .w_full()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(ask_head(glyph, color, title, meta.map(Into::into), ui))
        .children(counts)
        .when(pending.from_agent, |row| {
            row.child(ui::badge(tr("Subagent"), ui.violet))
        })
        .children(open_diff)
        .into_any_element()
}

/// Wrapping header for `AskUserQuestion` cards so step counter, topic header, and the
/// "several can be picked" label never truncate in compact or narrow windows.
fn render_question_header(
    questions: &[Question],
    step: usize,
    title: String,
    from_agent: bool,
    ui: UiColors,
) -> AnyElement {
    let header = questions
        .get(step)
        .map(|question| question.header.clone())
        .filter(|header| !header.is_empty());
    let count =
        (questions.len() > 1).then(|| trf("question {0} of {1}", &[&(step + 1), &questions.len()]));
    let several = questions
        .get(step)
        .filter(|question| question.multi_select)
        .map(|_| tr("several can be picked").to_string());
    let step_meta: Vec<String> = count.into_iter().chain(header).collect();
    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(8.))
        .gap_y(px(3.))
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(7.))
                .text_size(px(theme::TEXT_MD))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ui.foreground)
                .child(icon(IconName::Question, ui.accent).size(px(15.)))
                .child(title),
        )
        .when(!step_meta.is_empty(), |row| {
            row.child(
                div()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .child(step_meta.join(" · ")),
            )
        })
        .children(several.map(|label| {
            div()
                .px(px(6.))
                .py(px(1.))
                .rounded(px(6.))
                .bg(UiColors::tint(ui.foreground, 0.06))
                .text_size(px(theme::TEXT_XS))
                .text_color(ui.text_muted)
                .child(label)
        }))
        .when(from_agent, |row| {
            row.child(ui::badge(tr("Subagent"), ui.violet))
        })
        .into_any_element()
}

/// The details of a tool card: the command, the URL, the path; why it asks.
pub(in crate::ui::cards) fn render_tool_details(
    pending: &Pending,
    cwd: &Path,
    ui: UiColors,
) -> Option<AnyElement> {
    let (code, note) = tool_details(pending, cwd);
    // Why it asks (a path outside the project…), and the path it is about.
    let reason = pending.reason.clone().filter(|reason| !reason.is_empty());
    let path = pending
        .blocked_path
        .as_ref()
        .map(|path| short_path(path, cwd))
        .filter(|path| code.as_deref() != Some(path.as_str()));
    let folder = matches!(pending.tool.as_str(), "Bash" | "run_command")
        .then(|| short_path(&cwd.to_string_lossy(), Path::new("")));
    if code.is_none() && note.is_none() && reason.is_none() && path.is_none() {
        return None;
    }
    let id = pending.id.as_str();
    Some(
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(6.))
            .children(note.filter(|note| !note.is_empty()).map(|note| {
                div()
                    .id(SharedString::from(format!("claude-card-note-{id}")))
                    .w_full()
                    .min_w_0()
                    .max_h(px(NOTE_MAX_HEIGHT))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .child(div().w_full().min_w_0().child(note))
            }))
            .children(code.map(|code| code_box(id, visible(&code), PREVIEW_MAX_HEIGHT, ui)))
            .children(folder.map(|folder| {
                div()
                    .w_full()
                    .truncate()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .child(trf("Folder: {0}", &[&folder]))
            }))
            .children(reason.map(|reason| {
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .items_start()
                    .gap(px(6.))
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.warning)
                    .child(icon(IconName::Warning, ui.warning).size(px(12.)).mt(px(2.)))
                    .child(
                        div()
                            .id(SharedString::from(format!("claude-card-reason-{id}")))
                            .flex_1()
                            .min_w_0()
                            .max_h(px(NOTE_MAX_HEIGHT))
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .child(div().w_full().min_w_0().child(reason)),
                    )
            }))
            .children(path.map(|path| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .min_w_0()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .child(icon(IconName::File, ui.dim).size(px(12.)))
                    .child(div().min_w_0().truncate().child(trf("Path: {0}", &[&path])))
            }))
            .into_any_element(),
    )
}

/// A command or a URL in the code font on a quiet strip; long text scrolls.
pub(in crate::ui::cards) fn code_box(
    id: &str,
    code: String,
    height: f32,
    ui: UiColors,
) -> impl IntoElement + use<> {
    code_line(code, ui)
        .id(SharedString::from(format!("claude-card-code-{id}")))
        .max_h(px(height))
        .overflow_y_scroll()
}

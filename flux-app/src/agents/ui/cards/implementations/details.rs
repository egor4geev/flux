use std::path::Path;

use flux_agent::session::{Pending, PendingKind};
use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, FontWeight, SharedString, div, px};

use crate::agents::chat::{ClaudeChat, ClaudeChatEvent};
use crate::agents::model::cards::{
    line_counts, request_title_for, short_path, tool_details, tool_title,
};
use crate::agents::ui::cards::PREVIEW_MAX_HEIGHT;
use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, UiColors};
use crate::i18n::{tr, trf};

pub(in crate::agents::ui::cards) const NOTE_MAX_HEIGHT: f32 = 84.;

/// The card's title row: the tool's icon, what it asks, a "Subagent" chip; Open Diff on edits.
pub(in crate::agents::ui::cards) fn render_header(
    pending: &Pending,
    agent_name: &str,
    cwd: &Path,
    ui: UiColors,
    cx: &mut Context<ClaudeChat>,
) -> AnyElement {
    let (icon_name, title, detail): (IconName, String, Option<String>) = match &pending.kind {
        PendingKind::Edit(proposal) => {
            let title = request_title_for(pending, agent_name);
            let folder = proposal
                .path
                .parent()
                .map(|dir| short_path(&dir.to_string_lossy(), cwd))
                .filter(|dir| dir != ".");
            let icon_name = if proposal.original.is_none() {
                IconName::FilePlus
            } else {
                IconName::Pencil
            };
            (icon_name, title, folder)
        }
        PendingKind::Plan { .. } => (IconName::Plan, trf("{0}'s plan", &[&agent_name]), None),
        PendingKind::Questions(questions) => (
            IconName::Question,
            trf("{0} asks", &[&agent_name]),
            (questions.len() > 1).then(|| trf("{0} questions", &[&questions.len()])),
        ),
        PendingKind::Tool => {
            let (icon_name, title) = tool_title(pending);
            (icon_name, title, None)
        }
    };
    let counts = match &pending.kind {
        PendingKind::Edit(proposal) => proposal
            .proposed
            .as_ref()
            .ok()
            .map(|text| line_counts(proposal.original.as_deref().unwrap_or(""), text)),
        _ => None,
    };
    let open_diff = match &pending.kind {
        PendingKind::Edit(proposal) if proposal.proposed.is_ok() => {
            let id = pending.id.clone();
            Some(
                ui::icon_button(
                    SharedString::from(format!("claude-open-diff-{id}")),
                    IconName::Diff,
                    ui,
                )
                .tooltip(ui::tooltip(tr("Open Diff"), None))
                .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                    cx.emit(ClaudeChatEvent::OpenProposal(id.clone()))
                })),
            )
        }
        _ => None,
    };
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .min_w_0()
        .child(
            div()
                .flex_none()
                .size(px(22.))
                .rounded(px(6.))
                .flex()
                .items_center()
                .justify_center()
                .bg(UiColors::tint(ui.accent, 0.18))
                .child(icon(icon_name, ui.accent_text).size(px(13.))),
        )
        .child(
            div()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .children(counts.map(|(added, removed)| {
            div()
                .flex_none()
                .flex()
                .gap(px(4.))
                .text_size(px(theme::TEXT_SM))
                .font_family(theme::code_font())
                .when(added > 0, |row| {
                    row.child(div().text_color(ui.diff_added).child(format!("+{added}")))
                })
                .when(removed > 0, |row| {
                    row.child(
                        div()
                            .text_color(ui.diff_deleted)
                            .child(format!("−{removed}")),
                    )
                })
        }))
        .children(detail.map(|detail| {
            div()
                .min_w_0()
                .truncate()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.dim)
                .child(detail)
        }))
        .when(pending.from_agent, |row| {
            row.child(ui::badge(tr("Subagent"), ui.violet))
        })
        .child(div().flex_1())
        .children(open_diff)
        .into_any_element()
}

/// The details of a tool card: the command, the URL, the path; why it asks.
pub(in crate::agents::ui::cards) fn render_tool_details(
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
            .children(code.map(|code| code_box(id, code, ui)))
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

/// A command or a URL in the code font, in a quiet box; long text scrolls.
fn code_box(id: &str, code: String, ui: UiColors) -> impl IntoElement {
    div()
        .id(SharedString::from(format!("claude-card-code-{id}")))
        .w_full()
        .min_w_0()
        .max_h(px(PREVIEW_MAX_HEIGHT))
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .px(px(8.))
        .py(px(6.))
        .rounded(px(ui::RADIUS_SM))
        .bg(ui.input_background)
        .border_1()
        .border_color(ui.input_border)
        .font_family(theme::code_font())
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.foreground)
        .child(div().w_full().min_w_0().child(code))
}

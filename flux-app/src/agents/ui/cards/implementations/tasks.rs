use flux_agent::Session;
use flux_agent::session::TaskStatus;
use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, Entity, FontWeight, SharedString, Window, div, px};

use crate::agents::chat::ClaudeChat;
use crate::agents::session::ClaudeSession;
use crate::agents::ui::cards::CardsState;
use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::motion::unfold_style;
use crate::base::theme::{self, UiColors};
use crate::i18n::tr;

/// Claude's task list: "Tasks 2/5" and the task in progress; the list when expanded.
pub(in crate::agents::ui::cards) fn render_tasks(
    state: &CardsState,
    model: &Session,
    ui: UiColors,
    window: &Window,
    cx: &mut Context<ClaudeChat>,
) -> Option<AnyElement> {
    if model.tasks.is_empty() {
        return None;
    }
    let done = model
        .tasks
        .iter()
        .filter(|task| task.status == TaskStatus::Completed)
        .count();
    let current = model
        .tasks
        .iter()
        .find(|task| task.status == TaskStatus::InProgress)
        .map(|task| {
            task.active_form
                .clone()
                .unwrap_or_else(|| task.subject.clone())
        });
    let collapsed = state.tasks_collapsed;
    let count = model.tasks.len();
    let openness = state.tasks_disclosure.chevron(&(), !collapsed, window);
    let header = div()
        .id("claude-tasks-header")
        .flex()
        .items_center()
        .gap(px(6.))
        .h(px(24.))
        .px(px(4.))
        .rounded(px(ui::RADIUS_SM))
        .cursor_pointer()
        .hover(move |style| style.bg(ui.hover))
        .on_click(cx.listener(move |chat, _: &ClickEvent, _, cx| {
            let cards = &mut chat.cards;
            cards.tasks_collapsed = !cards.tasks_collapsed;
            let open = !cards.tasks_collapsed;
            cards.tasks_disclosure.toggled((), open);
            cards
                .tasks_disclosure
                .rows_changed(|_| open.then_some(0..count));
            cx.notify();
        }))
        .child(crate::base::icons::chevron(openness, ui.dim).size(px(12.)))
        .child(icon(IconName::Checklist, ui.text_muted).size(px(14.)))
        .child(
            div()
                .flex_none()
                .font_weight(FontWeight::MEDIUM)
                .child(tr("Tasks")),
        )
        .child(
            div()
                .flex_none()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.dim)
                .child(format!("{done}/{}", model.tasks.len())),
        )
        .children(current.filter(|_| collapsed).map(|current| {
            div()
                .min_w_0()
                .truncate()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.accent_text)
                .child(current)
        }));
    let list = (!collapsed).then(|| {
        div().flex().flex_col().gap(px(1.)).pl(px(22.)).children(
            model.tasks.iter().enumerate().map(|(index, task)| {
                let (mark, color, text): (AnyElement, _, String) = match task.status {
                    TaskStatus::Pending => (
                        ui::radio(("claude-task", index), false, ui).into_any_element(),
                        ui.text_muted,
                        task.subject.clone(),
                    ),
                    TaskStatus::InProgress => (
                        ui::radio(("claude-task", index), true, ui).into_any_element(),
                        ui.foreground,
                        task.active_form
                            .clone()
                            .unwrap_or_else(|| task.subject.clone()),
                    ),
                    TaskStatus::Completed => (
                        icon(IconName::CheckCircle, ui.success)
                            .size(px(14.))
                            .into_any_element(),
                        ui.dim,
                        task.subject.clone(),
                    ),
                };
                let row = div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .min_h(px(22.))
                    .child(mark)
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_color(color)
                            .when(task.status == TaskStatus::Completed, |text| {
                                text.line_through()
                            })
                            .when(task.status == TaskStatus::InProgress, |text| {
                                text.font_weight(FontWeight::MEDIUM)
                            })
                            .child(text),
                    );
                unfold_style(row, state.tasks_disclosure.unfold(index, window))
            }),
        )
    });
    Some(
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(2.))
            .px(px(6.))
            .py(px(4.))
            .rounded(px(ui::RADIUS_MD))
            .border_1()
            .border_color(ui.island_border)
            .child(header)
            .children(list)
            .into_any_element(),
    )
}

/// Commands and agents running in the background, each with Stop. A click on a row shows what it
/// runs (part 10.5): an agent's live conversation on the chat's place, as Watch on its card does;
/// a command's card in the conversation.
pub(in crate::agents::ui::cards) fn render_background(
    session: &Entity<ClaudeSession>,
    model: &Session,
    ui: UiColors,
    cx: &mut Context<ClaudeChat>,
) -> Option<AnyElement> {
    if model.background.is_empty() {
        return None;
    }
    let chat = cx.entity().downgrade();
    let rows = model.background.iter().map(|task| {
        let agent = task.task_type.contains("agent");
        let session = session.clone();
        let task_id = task.task_id.clone();
        let shown = task.task_id.clone();
        let chat = chat.clone();
        div()
            .id(SharedString::from(format!(
                "claude-background-{}",
                task.task_id
            )))
            .flex()
            .items_center()
            .gap(px(8.))
            .min_h(px(28.))
            .px(px(6.))
            .rounded(px(ui::RADIUS_SM))
            .cursor_pointer()
            .hover(move |style| style.bg(ui.hover))
            .tooltip(ui::tooltip(
                if agent {
                    tr("Watch the agent")
                } else {
                    tr("Show the command")
                },
                None,
            ))
            .on_click(move |_: &ClickEvent, window, cx| {
                chat.update(cx, |chat, cx| chat.show_background_task(&shown, window, cx))
                    .ok();
            })
            .child(
                icon(
                    if agent {
                        IconName::Agent
                    } else {
                        IconName::Terminal
                    },
                    ui.text_muted,
                )
                .size(px(14.)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(task.description.clone()),
            )
            .child(
                ui::text_button(
                    SharedString::from(format!("claude-stop-task-{}", task.task_id)),
                    tr("Stop"),
                    false,
                    ui,
                )
                .on_click(move |_: &ClickEvent, _, cx| {
                    // Stop only: the row under the button doesn't open the task.
                    cx.stop_propagation();
                    let task_id = task_id.clone();
                    session.update(cx, |session, cx| session.stop_task(task_id, cx))
                }),
            )
    });
    Some(
        div()
            .flex_none()
            .flex()
            .flex_col()
            .px(px(6.))
            .py(px(4.))
            .rounded(px(ui::RADIUS_MD))
            .border_1()
            .border_color(ui.island_border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .h(px(24.))
                    .px(px(4.))
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .child(tr("In the background")),
                    )
                    .child(
                        div()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.dim)
                            .child(model.background.len().to_string()),
                    ),
            )
            .children(rows)
            .into_any_element(),
    )
}

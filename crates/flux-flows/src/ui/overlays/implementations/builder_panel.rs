use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, Focusable, FontWeight, Stateful, Window, div, px};

use crate::service;
use crate::ui::builder_chat;
use crate::ui::editor::FlowsView;
use crate::ui::inspector::{half_segment, insp_area};
use crate::view::ai_builder::AiBuilderMode;
use flux_base::components::{self as ui, NoticeKind};
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, UiColors};

/// Requests to start from, for a new flow and for the open one.
const NEW_EXAMPLES: [&str; 3] = [
    "Every weekday at 09:00 create a git worktree, run cargo test, and notify on failure",
    "Every 60 minutes inspect open tasks in an isolated worktree and send a report",
    "Summarize incoming messages, filter with a fast router, and prepare a draft for approval",
];
const EDIT_EXAMPLES: [&str; 3] = [
    "Add Quiet Hours 23:00–09:00 before the agent",
    "Insert a Project check block running cargo test and notify on failure",
    "Add a Human approval step before sending",
];

/// The head of the right island: what it holds and its buttons.
pub(in crate::ui) fn right_head(ui: UiColors) -> Div {
    div()
        .flex_none()
        .min_h(px(52.))
        .pl(px(13.))
        .pr(px(9.))
        .py(px(8.))
        .flex()
        .items_center()
        .gap(px(9.))
        .text_color(ui.foreground)
}

impl FlowsView {
    /// The builder in the right island: the flow's chat, or how to start one; or the
    /// conversation of an agent's step.
    pub(in crate::ui) fn render_builder(&self, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let column = div().flex_1().min_h_0().w_full().flex().flex_col();
        if let Some(step) = &self.step_chat {
            return column
                .child(self.step_chat_head(step, ui, cx))
                .child(step_chat_body(step, ui, cx));
        }
        let column = column.child(self.builder_head(ui, cx));
        match self.visible_builder() {
            Some(builder) => column.child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(builder.chat.clone()),
            ),
            None => column
                .child(self.builder_start(ui, cx))
                .child(self.builder_compose(ui, cx)),
        }
    }

    fn builder_head(&self, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let can_change = self.builder_agent_can_change(cx);
        let title = trf("Building with {0}", &[&self.builder_agent_name(cx)]);
        right_head(ui)
            .child(self.builder_icon(18., ui, cx))
            .child(
                div().flex_1().min_w_0().flex().child(
                    div()
                        .id("builder-agent")
                        .min_w_0()
                        .h(px(28.))
                        .px(px(6.))
                        .ml(px(-6.))
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .rounded(px(ui::RADIUS_SM))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(div().min_w_0().truncate().child(title))
                        .when(can_change, |name| {
                            name.cursor_pointer()
                                .hover(move |style| style.bg(ui.hover))
                                .tooltip(ui::tooltip(tr("Choose the agent"), None))
                                .child(icon(IconName::ChevronDown, ui.text_muted).size(px(12.)))
                                .on_click(cx.listener(
                                    |this, event: &gpui::ClickEvent, window, cx| {
                                        this.open_builder_agent_menu(event.position(), window, cx)
                                    },
                                ))
                        }),
                ),
            )
            .when(self.visible_builder().is_some(), |head| {
                head.child(
                    ui::icon_button("builder-new-chat", IconName::Plus, ui)
                        .tooltip(ui::tooltip(tr("New chat"), None))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.restart_builder_chat(window, cx);
                        })),
                )
            })
            .child(
                ui::icon_button("builder-close", IconName::Close, ui)
                    .tooltip(ui::tooltip(tr("Hide"), Some("Esc".into())))
                    .on_click(cx.listener(|this, _, window, cx| this.close_ai_builder(window, cx))),
            )
    }

    /// Before a chat: what to change, and requests to start from.
    fn builder_start(&self, ui: UiColors, cx: &mut Context<Self>) -> Stateful<Div> {
        let can_edit = self
            .current_flow(cx)
            .is_some_and(|flow| !flow.nodes.is_empty());
        let editing = can_edit && self.ai_builder_mode == AiBuilderMode::EditCurrent;
        let examples = if editing { EDIT_EXAMPLES } else { NEW_EXAMPLES };
        div()
            .id("flows-builder-empty")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(13.))
            .pb(px(12.))
            .when(can_edit, |body| body.child(self.builder_mode(editing, ui, cx)))
            .child(
                div()
                    .pt(px(6.))
                    .text_size(px(13.))
                    .line_height(px(19.))
                    .text_color(ui.text_muted)
                    .child(tr(
                        "Describe the automation. The agent asks what is unclear and puts each version on the canvas.",
                    )),
            )
            .when(self.builder_new.is_some() && !self.builder_show_new, |body| {
                body.child(
                    div().mt(px(10.)).flex().child(
                        ui::text_button(
                            "builder-back-to-new",
                            tr("Back to the new workflow's chat"),
                            false,
                            ui,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.builder_show_new = true;
                            cx.notify();
                        })),
                    ),
                )
            })
            .child(
                div()
                    .pt(px(16.))
                    .pb(px(6.))
                    .text_size(px(11.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ui.text_muted)
                    .child(tr("Examples")),
            )
            .children(examples.into_iter().enumerate().map(|(index, example)| {
                let text = tr(example);
                div()
                    .id(("ai-example", index))
                    .mb(px(6.))
                    .px(px(10.))
                    .py(px(8.))
                    .rounded(px(ui::RADIUS_SM))
                    .border_1()
                    .border_color(ui.elevated_border)
                    .text_size(px(theme::TEXT_SM + 0.5))
                    .line_height(px(17.))
                    .text_color(ui.text_soft)
                    .cursor_pointer()
                    .hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
                    .child(text)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.ai_builder_input
                            .update(cx, |input, cx| input.set_text(text, cx));
                        this.ai_builder_error = None;
                        window.focus(&this.ai_builder_input.focus_handle(cx));
                        cx.notify();
                    }))
            }))
    }

    /// «Edit the open one | New flow».
    fn builder_mode(&self, editing: bool, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let view = cx.entity().downgrade();
        let width = self.panel_layout(cx).right_width;
        div()
            .pt(px(2.))
            .pb(px(6.))
            .flex()
            .child(self.builder_segments.control(
                "builder-mode",
                usize::from(!editing),
                28.,
                [tr("Edit current"), tr("New flow")].map(|label| half_segment(label, width)),
                move |index, _, cx| {
                    let _ = view.update(cx, |this, cx| {
                        this.ai_builder_mode = if index == 0 {
                            AiBuilderMode::EditCurrent
                        } else {
                            AiBuilderMode::CreateNew
                        };
                        cx.notify();
                    });
                },
                ui,
            ))
    }

    /// The request's field at the island's foot, with the error of the last try over it.
    fn builder_compose(&self, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let ready = !self.ai_builder_input.read(cx).text().trim().is_empty();
        let about = self
            .current_flow(cx)
            .filter(|flow| {
                !flow.nodes.is_empty() && self.ai_builder_mode == AiBuilderMode::EditCurrent
            })
            .map_or_else(|| tr("New flow").to_string(), |flow| flow.name);
        div()
            .flex_none()
            .px(px(10.))
            .pb(px(10.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .children(
                self.ai_builder_error
                    .clone()
                    .map(|error| ui::notice(NoticeKind::Error, error, ui)),
            )
            .child(
                insp_area(&self.ai_builder_input, 88., ui, cx)
                    .rounded(px(ui::RADIUS_MD))
                    .justify_between()
                    .gap(px(6.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(7.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(11.5))
                                    .text_color(ui.text_muted)
                                    .child(about),
                            )
                            .child(self.builder_send(ready, ui, cx)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.text_muted)
                    .child(icon(IconName::Shield, ui.success).size(px(12.)))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .child(tr("Approval stays required · ⌘Z to undo")),
                    ),
            )
    }

    fn builder_send(&self, ready: bool, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        let button = div()
            .id("ai-builder-submit")
            .flex_none()
            .size(px(28.))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(ui.accent)
            .cursor_pointer()
            .tooltip(ui::tooltip(tr("Build workflow"), Some("↵".into())))
            .child(icon(IconName::ArrowUp, ui.on_accent).size(px(15.)));
        ui::available(button, ready)
            .on_click(cx.listener(|this, _, window, cx| this.submit_ai_builder(window, cx)))
            .into_any_element()
    }

    /// The head over a step's conversation: what it is of, and the way to a tab of its own.
    fn step_chat_head(
        &self,
        step: &builder_chat::StepChat,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let to_tab = step.chat.as_ref().map(|chat| {
            let session = chat.read(cx).session().clone();
            ui::icon_button("step-chat-tab", IconName::ArrowUpRight, ui)
                .tooltip(ui::tooltip(tr("Open in a tab"), None))
                .on_click(cx.listener(move |_, _, _, cx| {
                    let session = session.clone();
                    // After the click: the window is busy dispatching it.
                    cx.defer(move |cx| service::open_session_tab(session, cx));
                }))
        });
        right_head(ui)
            .child(icon(IconName::Chat, ui.accent_text).size(px(17.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(step.title.clone()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(11.5))
                            .text_color(ui.text_muted)
                            .child(step.agent.clone()),
                    ),
            )
            .children(to_tab)
            .child(
                ui::icon_button("step-chat-close", IconName::Close, ui)
                    .tooltip(ui::tooltip(tr("Close"), Some("Esc".into())))
                    .on_click(cx.listener(|this, _, window: &mut Window, cx| {
                        this.close_step_chat(window, cx)
                    })),
            )
    }
}

/// A step's conversation: read-only, since it belongs to the flow.
fn step_chat_body(step: &builder_chat::StepChat, ui: UiColors, cx: &gpui::App) -> AnyElement {
    let gone = step
        .chat
        .as_ref()
        .is_none_or(|chat| chat.read(cx).session().read(cx).history_failed());
    if gone {
        return div()
            .flex_1()
            .p(px(13.))
            .text_size(px(13.))
            .text_color(ui.text_muted)
            .child(tr("The history of this step is unavailable."))
            .into_any_element();
    }
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .children(step.chat.clone())
        .into_any_element()
}

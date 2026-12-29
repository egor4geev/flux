//! Top bar of [`StandaloneBoard`](crate::ui::standalone::StandaloneBoard): navigation, title,
//! data freshness pill, explicit refresh confirmation bar, page-ask bar, and quiet edge handle.

use std::cell::Cell;
use std::rc::Rc;

use flux_base::components as ui;
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::motion;
use flux_base::theme::{Theme, UiColors};
use gpui::prelude::*;
use gpui::{
    AnyElement, Bounds, ClickEvent, Context, Div, FontWeight, MouseButton, MouseDownEvent, Pixels,
    Stateful, Window, canvas, div, point, px,
};

use crate::api::gallery::SavedBoardSummary;
use crate::api::standalone::{StandaloneChatTarget, StandaloneEvent, StandaloneRefreshStatus};
use crate::model::implementations::gallery_dates::data_freshness;
use crate::ui::gallery::agent_mark;
use crate::ui::panel::render_network_button;
use crate::ui::standalone::enums::standalone_bar_mode::StandaloneBarMode;
use crate::ui::standalone::structs::standalone_board::StandaloneBoard;

const BAR_HEIGHT: f32 = 44.;

impl StandaloneBoard {
    /// Renders the standalone top bar (pushes the page stage down, never floats over it).
    pub(in crate::ui::standalone) fn render_bar(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        if self.quiet_bar
            && self.bar_mode == StandaloneBarMode::Normal
            && self.ask_menu.is_none()
            && self.network.pending.is_none()
            && !self.network.panel_open
        {
            return self.render_quiet_edge(ui, cx).into_any_element();
        }
        let width = f32::from(window.viewport_size().width);
        let narrow = width <= 740.;
        let expandable = matches!(self.bar_mode, StandaloneBarMode::PageAsk { .. });
        let content = if cfg!(windows)
            && let Some(options) = self.render_ask_menu(cx)
        {
            options
        } else {
            match &self.bar_mode {
                StandaloneBarMode::Normal => self.render_normal_bar(narrow, ui, cx),
                StandaloneBarMode::RefreshConfirm => {
                    self.render_refresh_confirm_bar(narrow, ui, cx)
                }
                StandaloneBarMode::PageAsk { prompt, .. } => {
                    self.render_page_ask_bar(prompt.clone(), narrow, ui, cx)
                }
            }
            .into_any_element()
        };
        div()
            .flex_none()
            .w_full()
            .when(expandable, |bar| bar.min_h(px(BAR_HEIGHT)))
            .when(!expandable, |bar| bar.h(px(BAR_HEIGHT)))
            .bg(ui.elevated)
            .border_b_1()
            .border_color(ui.divider)
            .child(content)
            .into_any_element()
    }

    fn render_quiet_edge(&self, ui: UiColors, cx: &mut Context<Self>) -> Stateful<Div> {
        div()
            .id("standalone-quiet-edge")
            .flex_none()
            .w_full()
            .h(px(14.))
            .bg(ui.editor)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .tooltip(ui::tooltip(tr("Show toolbar"), None))
            .child(
                div()
                    .w(px(40.))
                    .h(px(3.))
                    .rounded(px(2.))
                    .bg(UiColors::tint(ui.foreground, 0.22)),
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.quiet_bar = false;
                cx.notify();
            }))
    }

    fn render_normal_bar(&self, narrow: bool, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let Some(board) = self.session.current() else {
            return div();
        };
        let freshness = data_freshness(board.data_at_unix, self.now_unix());
        let multiple = self.session.len() > 1;

        let weak = cx.weak_entity();
        let network_btn = render_network_button(
            "standalone",
            &self.network,
            !narrow,
            ui,
            Rc::new(move |action, _, cx| {
                weak.update(cx, |_, cx| cx.emit(StandaloneEvent::Network(action)))
                    .ok();
            }),
        );

        div()
            .size_full()
            .px(px(12.))
            .flex()
            .items_center()
            .gap(px(6.))
            .child(self.back_button(ui, cx))
            .when(multiple, |bar| bar.child(self.neighbor_controls(ui, cx)))
            .child(board_identity(board, ui))
            .when(!narrow, |bar| {
                bar.children(freshness.map(|info| data_pill(&info.label, info.stale, ui)))
            })
            .child(div().flex_1())
            .children(self.refresh_status_badge(board, ui))
            .child(network_btn)
            .when(self.session.can_refresh(), |bar| {
                bar.child(self.refresh_button(narrow, ui, cx))
            })
            .child(self.ask_agent_button(narrow, ui, cx))
    }

    fn back_button(&self, ui: UiColors, cx: &mut Context<Self>) -> Stateful<Div> {
        div()
            .id("standalone-back")
            .flex_none()
            .h(px(30.))
            .pl(px(6.))
            .pr(px(10.))
            .rounded(px(8.))
            .flex()
            .items_center()
            .gap(px(4.))
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(ui.text_soft)
            .cursor_pointer()
            .hover(move |s| s.bg(ui.hover).text_color(ui.foreground))
            .active(motion::press)
            .tooltip(ui::tooltip(tr("Back"), Some("Esc".into())))
            .child(icon(IconName::ChevronLeft, ui.text_muted).size(px(15.)))
            .child(tr("Back"))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.emit_back(cx)))
    }

    fn neighbor_controls(&self, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let pos = self.session.index() + 1;
        let total = self.session.len();
        let can_prev = self.session.can_prev();
        let can_next = self.session.can_next();

        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(2.))
            .pl(px(2.))
            .pr(px(4.))
            .child(nav_arrow(
                "standalone-prev",
                IconName::ChevronLeft,
                tr("Previous board"),
                can_prev,
                -1,
                ui,
                cx,
            ))
            .child(
                div()
                    .px(px(4.))
                    .text_size(px(12.))
                    .text_color(ui.text_muted)
                    .whitespace_nowrap()
                    .child(format!("{pos} / {total}")),
            )
            .child(nav_arrow(
                "standalone-next",
                IconName::ChevronRight,
                tr("Next board"),
                can_next,
                1,
                ui,
                cx,
            ))
            .child(div().w(px(1.)).h(px(16.)).ml(px(4.)).bg(ui.divider))
    }

    fn refresh_status_badge(&self, board: &SavedBoardSummary, ui: UiColors) -> Option<AnyElement> {
        match self.session.refresh_status() {
            StandaloneRefreshStatus::Idle => None,
            StandaloneRefreshStatus::Refreshing => {
                let agent = board.resolved_agent_name().unwrap_or("Agent");
                Some(
                    div()
                        .flex_none()
                        .px(px(6.))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(12.5))
                        .text_color(ui.text_soft)
                        .whitespace_nowrap()
                        .child(ui::pulse_dot("standalone-refresh-dot", 6., ui.accent))
                        .child(trf("{0} is refreshing data…", &[&agent]))
                        .into_any_element(),
                )
            }
            StandaloneRefreshStatus::Fresh => Some(
                div()
                    .flex_none()
                    .px(px(6.))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .text_size(px(12.5))
                    .text_color(ui.text_soft)
                    .whitespace_nowrap()
                    .child(icon(IconName::CheckCircle, ui.success).size(px(14.)))
                    .child(tr("Data is fresh"))
                    .into_any_element(),
            ),
            StandaloneRefreshStatus::Failed(reason) => Some(
                div()
                    .flex_none()
                    .max_w(px(220.))
                    .px(px(6.))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .text_size(px(12.))
                    .text_color(ui.error)
                    .child(icon(IconName::Warning, ui.error).size(px(14.)))
                    .child(div().min_w_0().truncate().child(reason.clone()))
                    .into_any_element(),
            ),
        }
    }

    fn refresh_button(&self, narrow: bool, ui: UiColors, cx: &mut Context<Self>) -> Stateful<Div> {
        let busy = matches!(
            self.session.refresh_status(),
            StandaloneRefreshStatus::Refreshing
        );
        div()
            .id("standalone-refresh")
            .flex_none()
            .h(px(30.))
            .px(px(if narrow { 8. } else { 10. }))
            .rounded(px(8.))
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(if busy {
                ui.text_disabled
            } else {
                ui.foreground
            })
            .when(!busy, |btn| {
                btn.cursor_pointer()
                    .hover(move |s| s.bg(ui.hover))
                    .active(motion::press)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.open_refresh_confirm(cx);
                    }))
            })
            .tooltip(ui::tooltip(tr("Refresh Data"), None))
            .child(icon(IconName::Refresh, if busy { ui.dim } else { ui.text_muted }).size(px(14.)))
            .when(!narrow, |btn| btn.child(tr("Refresh")))
    }

    fn ask_agent_button(
        &self,
        narrow: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let bounds: Rc<Cell<Bounds<Pixels>>> = Rc::default();
        let measured = bounds.clone();
        div()
            .id("standalone-ask-agent")
            .relative()
            .flex_none()
            .h(px(30.))
            .px(px(if narrow { 8. } else { 10. }))
            .rounded(px(8.))
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(ui.foreground)
            .cursor_pointer()
            .hover(move |s| s.bg(ui.hover))
            .active(motion::press)
            .tooltip(ui::tooltip(tr("Ask Agent"), None))
            .child(
                canvas(move |at, _, _| measured.set(at), |_, _, _, _| {})
                    .absolute()
                    .inset_0(),
            )
            .child(icon(IconName::Chat, ui.text_muted).size(px(14.)))
            .when(!narrow, |btn| btn.child(tr("Ask Agent")))
            .child(icon(IconName::ChevronDown, ui.dim).size(px(12.)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    let at = bounds.get();
                    this.toggle_ask_menu(point(at.right(), at.bottom() + px(4.)), cx);
                }),
            )
    }

    fn render_refresh_confirm_bar(
        &self,
        narrow: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(board) = self.session.current() else {
            return div();
        };
        let has_chat = board
            .chat_title
            .as_deref()
            .is_some_and(|title| !title.is_empty());
        let prompt_line = if narrow {
            tr("Refresh data via agent?").to_string()
        } else {
            trf("Ask agent to refresh data for “{0}”?", &[&board.title])
        };

        div()
            .size_full()
            .px(px(14.))
            .bg(UiColors::tint(ui.accent, 0.08))
            .flex()
            .items_center()
            .gap(px(8.))
            .children(board.agent_id.as_deref().map(|id| agent_mark(id, 14., ui)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(13.))
                    .text_color(ui.foreground)
                    .child(prompt_line),
            )
            .when(has_chat, |bar| {
                bar.child(
                    ui::primary_button(
                        "standalone-refresh-board-chat",
                        tr("In board’s chat"),
                        true,
                        ui,
                    )
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.confirm_refresh(StandaloneChatTarget::BoardChat, cx);
                    })),
                )
                .child(
                    ui::text_button("standalone-refresh-new-chat", tr("In new chat"), false, ui)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.confirm_refresh(StandaloneChatTarget::NewChat, cx);
                        })),
                )
            })
            .when(!has_chat, |bar| {
                bar.child(
                    ui::primary_button(
                        "standalone-refresh-new-chat-only",
                        tr("In new chat"),
                        true,
                        ui,
                    )
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.confirm_refresh(StandaloneChatTarget::NewChat, cx);
                    })),
                )
            })
            .child(
                ui::icon_button("standalone-refresh-cancel", IconName::Close, ui)
                    .tooltip(ui::tooltip(tr("Cancel"), Some("Esc".into())))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.bar_mode = StandaloneBarMode::Normal;
                        cx.notify();
                    })),
            )
    }

    fn render_page_ask_bar(
        &self,
        text: String,
        narrow: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let board = self.session.current();
        let has_chat = board
            .and_then(|b| b.chat_title.as_deref())
            .is_some_and(|s| !s.is_empty());
        let caption = if narrow {
            text.clone()
        } else {
            trf("Ask agent: “{0}”", &[&text])
        };

        div()
            .w_full()
            .min_h(px(BAR_HEIGHT))
            .px(px(14.))
            .py(px(8.))
            .bg(UiColors::tint(ui.accent, 0.08))
            .flex()
            .items_start()
            .gap(px(8.))
            .children(
                board
                    .and_then(|b| b.agent_id.as_deref())
                    .map(|id| div().pt(px(4.)).child(agent_mark(id, 14., ui))),
            )
            .child(
                div()
                    .id("standalone-page-ask-text")
                    .flex_1()
                    .min_w_0()
                    .max_h(px(200.))
                    .overflow_y_scroll()
                    .pt(px(2.))
                    .text_size(px(13.))
                    .line_height(px(18.))
                    .text_color(ui.foreground)
                    .child(caption),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        ui::primary_button(
                            "standalone-ask-confirm",
                            if has_chat {
                                tr("In board’s chat")
                            } else {
                                tr("In new chat")
                            },
                            true,
                            ui,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _, cx| {
                                let target = if has_chat {
                                    StandaloneChatTarget::BoardChat
                                } else {
                                    StandaloneChatTarget::NewChat
                                };
                                this.confirm_page_ask(target, cx);
                            },
                        )),
                    )
                    .child(
                        ui::icon_button("standalone-ask-cancel", IconName::Close, ui)
                            .tooltip(ui::tooltip(tr("Cancel"), Some("Esc".into())))
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.bar_mode = StandaloneBarMode::Normal;
                                cx.notify();
                            })),
                    ),
            )
    }
}

fn board_identity(board: &SavedBoardSummary, ui: UiColors) -> Div {
    div()
        .min_w_0()
        .px(px(4.))
        .flex()
        .items_center()
        .gap(px(7.))
        .child(icon(board.category.icon(), ui.text_muted).size(px(15.)))
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_size(px(13.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ui.foreground)
                .child(board.title.clone()),
        )
}

fn data_pill(label: &str, stale: bool, ui: UiColors) -> Div {
    div()
        .flex_none()
        .px(px(8.))
        .py(px(2.))
        .rounded(px(6.))
        .text_size(px(12.))
        .whitespace_nowrap()
        .bg(if stale {
            UiColors::tint(ui.warning, 0.14)
        } else {
            ui.hover
        })
        .text_color(if stale { ui.warning } else { ui.text_muted })
        .child(label.to_string())
}

fn nav_arrow(
    id: &'static str,
    glyph: IconName,
    tip: &'static str,
    enabled: bool,
    delta: isize,
    ui: UiColors,
    cx: &mut Context<StandaloneBoard>,
) -> Stateful<Div> {
    div()
        .id(id)
        .size(px(26.))
        .rounded(px(7.))
        .flex()
        .items_center()
        .justify_center()
        .tooltip(ui::tooltip(tip, None))
        .child(
            icon(
                glyph,
                if enabled {
                    ui.text_soft
                } else {
                    ui.text_disabled
                },
            )
            .size(px(14.)),
        )
        .when(enabled, |btn| {
            btn.cursor_pointer()
                .hover(move |s| s.bg(ui.hover))
                .active(motion::press)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.step_neighbor(delta, window, cx);
                }))
        })
}

//! The list of the threads and their calls as it is drawn.

use std::ops::Range;

use flux_dap::{Place, StackFrame};
use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, Div, FontWeight, MouseButton, Stateful, Window, div, px,
    uniform_list,
};

use super::stack_keys::frame_of;
use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, Theme, UiColors};
use crate::debug::Stack;
use crate::debug::model::stack_rows::StackRow;
use crate::debug::ui::panel::DebugPanel;
use crate::i18n::{tr, trn};

const ROW: f32 = 26.;

impl DebugPanel {
    pub(in crate::debug::ui::panel) fn render_stack(&self, cx: &mut Context<Self>) -> AnyElement {
        let (stack, rows) = self.stack_rows(cx);
        if rows.is_empty() {
            return self.render_nothing(cx);
        }
        let at = self.stack_row(&stack, &rows);
        let several = stack.threads.iter().any(|thread| thread.process.is_some());
        let list = uniform_list(
            "debug-stack",
            rows.len(),
            cx.processor(move |this, range: Range<usize>, window: &mut Window, cx| {
                let ui = Theme::ui(cx);
                let focused = this.stack.focus.contains_focused(window, cx);
                let row = |index: usize| {
                    let look = match rows[index] {
                        StackRow::Thread(thread) => {
                            let open = this.is_open(&stack, stack.threads[thread].id);
                            render_thread(index, &stack, thread, open, several, ui)
                        }
                        StackRow::Libraries { count, .. } => render_fold(index, count, ui),
                        StackRow::More(_) => render_more(index, ui),
                        StackRow::Call { .. } => match frame_of(&stack, &rows[index]) {
                            Some(frame) => render_call(index, frame, ui),
                            None => render_more(index, ui),
                        },
                    };
                    let here = at == Some(index);
                    div().w_full().h(px(ROW)).child(
                        look.when(here, |row| {
                            row.bg(match focused {
                                true => ui.list_selected,
                                false => ui.list_selected_inactive,
                            })
                        })
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, window, _| window.focus(&this.stack.focus)),
                        )
                        .on_click(cx.listener(
                            move |this, event: &ClickEvent, _, cx| {
                                this.press_stack_row(index, event.click_count() == 2, cx)
                            },
                        )),
                    )
                };
                range.map(row).collect::<Vec<_>>()
            }),
        )
        .track_scroll(self.stack.scroll.clone())
        .size_full();
        div()
            .key_context("DebugRows")
            .track_focus(&self.stack.focus)
            .size_full()
            .p(px(6.))
            .child(list)
            .into_any_element()
    }
}

fn render_row(index: usize, ui: UiColors) -> Stateful<Div> {
    div()
        .id(index)
        .size_full()
        .px(px(7.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(px(ui::RADIUS_XS))
        .cursor_pointer()
        .whitespace_nowrap()
        .text_size(px(theme::TEXT_SM))
        .hover(move |row| row.bg(ui.hover))
}

fn render_thread(
    index: usize,
    stack: &Stack,
    thread: usize,
    open: bool,
    several: bool,
    ui: UiColors,
) -> Stateful<Div> {
    let thread = &stack.threads[thread];
    let stands = thread.stop.is_some();
    let (color, word) = match stands {
        true => (ui.warning, tr("paused")),
        false => (ui.success, tr("runs")),
    };
    let name = match (&thread.process, several) {
        (Some(process), true) if *process != thread.name => {
            format!("{process} · {}", thread.name)
        }
        _ => thread.name.clone(),
    };
    let chevron = match open {
        true => IconName::ChevronDown,
        false => IconName::ChevronRight,
    };
    render_row(index, ui)
        .child(div().flex_none().size(px(11.)).when(stands, |place| {
            place.child(icon(chevron, ui.dim).size(px(11.)))
        }))
        .child(div().flex_none().size(px(6.)).rounded_full().bg(color))
        .child(
            div()
                .id("name")
                .flex_1()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .text_color(if stands { ui.foreground } else { ui.text_muted })
                .tooltip(ui::tooltip(name.clone(), None))
                .child(name),
        )
        .child(ui::badge(word, if stands { color } else { ui.text_muted }))
}

fn render_call(index: usize, frame: &StackFrame, ui: UiColors) -> Stateful<Div> {
    if frame.label {
        return render_row(index, ui)
            .cursor_default()
            .pl(px(24.))
            .text_size(px(theme::TEXT_XS))
            .text_color(ui.dim)
            .child(frame.name.clone());
    }
    let place = place(frame);
    let about = match &frame.place {
        Some(at) => format!("{}\n{}:{}", frame.name, at.path.display(), at.line + 1),
        None => format!("{}\n{place}", frame.name),
    };
    render_row(index, ui)
        .pl(px(24.))
        // A call that isn't of the project is quieter.
        .text_color(match frame.library {
            true => ui.text_muted,
            false => ui.foreground,
        })
        .tooltip(ui::tooltip(about, None))
        .font_family(theme::code_font())
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(11.5))
                .child(frame.name.clone()),
        )
        .child(
            div()
                .flex_initial()
                .min_w_0()
                .truncate()
                .text_size(px(theme::TEXT_XS))
                .text_color(ui.text_muted)
                .child(place),
        )
}

/// `orders.js:18`, or that the call is in no file.
pub(super) fn place(frame: &StackFrame) -> String {
    match (&frame.place, &frame.source) {
        (Some(place), _) => spot(place),
        (None, Some(source)) => source.clone(),
        (None, None) => tr("no source code").to_string(),
    }
}

/// `orders.js:18`.
pub(super) fn spot(place: &Place) -> String {
    let name = place.path.file_name().unwrap_or_default();
    format!("{}:{}", name.to_string_lossy(), place.line + 1)
}

fn render_fold(index: usize, count: usize, ui: UiColors) -> Stateful<Div> {
    render_row(index, ui)
        .pl(px(24.))
        .text_size(px(11.5))
        .text_color(ui.text_muted)
        .child(icon(IconName::ChevronRight, ui.dim).size(px(10.)))
        .child(trn(
            count,
            "{n} more library frame",
            "{n} more library frames",
        ))
}

fn render_more(index: usize, ui: UiColors) -> Stateful<Div> {
    render_row(index, ui)
        .pl(px(24.))
        .text_size(px(11.5))
        .text_color(ui.accent_text)
        .child(tr("Show more frames"))
}

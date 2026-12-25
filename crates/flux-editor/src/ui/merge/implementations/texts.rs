//! The three texts side by side, with a strip for the buttons on each side of the result.

use gpui::prelude::*;
use gpui::{AnyElement, Context, ScrollWheelEvent, Window, div, px};

use crate::element::Shown;
use crate::model::merge::Pane;
use crate::ui::merge::implementations::columns::STRIP;
use crate::ui::merge::structs::columns::Columns;
use crate::ui::merge::{MergeView, Panes, State};
use flux_base::theme::Theme;

impl MergeView {
    /// The texts in a window `width` wide.
    pub(in crate::ui::merge) fn render_texts(
        &self,
        panes: &Panes,
        width: f32,
        cx: &Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let host = Some(cx.entity_id());
        let columns = Columns::new(width);
        let text = |pane: Pane| {
            let editor = panes.editors()[pane as usize].clone();
            let (left, width) = columns.of(pane);
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left(px(left))
                .w(px(width))
                .when(pane == Pane::Result, |result| {
                    result.border_x_1().border_color(ui.divider)
                })
                .child(Shown::new(editor.clone(), host, editor.into_any_element()))
        };
        let strip = |after: Pane| {
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left(px(columns.of(after).0 - STRIP))
                .w(px(STRIP))
                .on_scroll_wheel(cx.listener(|this, event: &ScrollWheelEvent, window, cx| {
                    this.scroll_by_strip(event, window, cx)
                }))
        };
        // The pane that leads is laid out first, and the others go where it is.
        let others = Pane::ALL.into_iter().filter(|pane| *pane != panes.driver);
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_hidden()
            .bg(ui.editor)
            .children([Pane::Result, Pane::Right].map(strip))
            .child(text(panes.driver))
            .child(self.render_link(panes, cx))
            .children(others.map(text))
            .child(self.render_overlay(cx))
            .into_any_element()
    }

    /// The wheel over a strip between the texts scrolls them too.
    fn scroll_by_strip(
        &mut self,
        event: &ScrollWheelEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let State::Ready(panes) = &self.state {
            let result = panes.result.clone();
            result.update(cx, |editor, cx| editor.on_scroll(event, window, cx));
        }
    }
}

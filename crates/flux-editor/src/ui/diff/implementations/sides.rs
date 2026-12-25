//! Side by side: the old text, the strip with the blocks' buttons, the new text.

use flux_git::Hunk;
use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, ScrollWheelEvent, div, px};

use crate::element::Shown;
use crate::model::diff::{Fold, Side};
use crate::ui::diff::{DiffView, MIDDLE};

impl DiffView {
    pub(in crate::ui::diff) fn render_sides(
        &self,
        shown: (Vec<Hunk>, Vec<Fold>),
        cx: &Context<Self>,
    ) -> AnyElement {
        let host = Some(cx.entity_id());
        let pane = |side: Side| -> Div {
            let editor = match side {
                Side::Left => &self.base_editor,
                Side::Right => &self.working,
            };
            let text = editor.clone().map(|editor| {
                let text = editor.clone().into_any_element();
                Shown::new(editor, host, text)
            });
            div().flex_1().min_w_0().h_full().children(text)
        };
        // The side that leads is laid out first, and the other one goes where it is.
        let (first, second) = match self.driver {
            Side::Left => (Side::Left, Side::Right),
            Side::Right => (Side::Right, Side::Left),
        };
        let strip = div()
            .flex_none()
            .w(px(MIDDLE))
            .h_full()
            .on_scroll_wheel(cx.listener(|this, event: &ScrollWheelEvent, window, cx| {
                this.scroll_by_strip(event, window, cx)
            }));
        let row = match first {
            Side::Left => div(),
            Side::Right => div().flex_row_reverse(),
        };
        row.relative()
            .flex_1()
            .min_h_0()
            .flex()
            .child(self.render_rows(shown, cx))
            .child(pane(first))
            .child(strip)
            .children(self.render_link(cx))
            .child(pane(second))
            .child(self.render_overlay(cx))
            .into_any_element()
    }

    /// The wheel over the strip between the texts scrolls them too.
    fn scroll_by_strip(
        &mut self,
        event: &ScrollWheelEvent,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        let host = Some(cx.entity_id());
        if let Some(editor) = self.texts().pop() {
            editor.update(cx, |editor, cx| {
                editor.in_view(host, |editor| editor.on_scroll(event, window, cx))
            });
        }
    }
}

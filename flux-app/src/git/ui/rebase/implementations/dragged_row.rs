use gpui::prelude::*;
use gpui::{Context, Render, Window, px};

use crate::base::components as ui;
use crate::base::theme::{self, Theme};
use crate::git::ui::rebase::DraggedRow;

impl Render for DraggedRow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        // Lifted, it pops out of the row under the pointer (its top left corner).
        crate::base::motion::Appear::pop((0., 0.)).apply(
            ("rebase-drag", self.index),
            ui::popover(ui)
                .px_2()
                .py_1()
                .text_size(px(theme::TEXT_SM))
                .child(self.label.clone()),
        )
    }
}

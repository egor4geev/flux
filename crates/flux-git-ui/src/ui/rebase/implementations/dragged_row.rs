use gpui::prelude::*;
use gpui::{Context, Render, Window, px};

use crate::ui::rebase::DraggedRow;
use flux_base::components as ui;
use flux_base::theme::{self, Theme};

impl Render for DraggedRow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        // Lifted, it pops out of the row under the pointer (its top left corner).
        flux_base::motion::Appear::pop((0., 0.)).apply(
            ("rebase-drag", self.index),
            ui::popover(ui)
                .px_2()
                .py_1()
                .text_size(px(theme::TEXT_SM))
                .child(self.label.clone()),
        )
    }
}

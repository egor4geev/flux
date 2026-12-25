use gpui::prelude::*;
use gpui::{Context, Render, Window, div, px};

use crate::components::{self as ui, RADIUS_SM};
use crate::icons::{file_icon, folder_icon};
use crate::motion;
use crate::theme::{self, Theme, UiColors};
use crate::ui::dragged_entry::DraggedEntry;

const ROW_HEIGHT: f32 = 26.;
const TEXT_SIZE: f32 = 13.;

impl Render for DraggedEntry {
    /// The dragged row's box lifts off the tree: it grows out of the pointer
    /// ([`motion::Appear::pop`]).
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let file = if self.is_dir {
            folder_icon(false, &ui)
        } else {
            file_icon(&self.name, &ui)
        };
        let preview = div()
            .flex()
            .items_center()
            .gap_1p5()
            .h(px(ROW_HEIGHT))
            .pl_2()
            .pr_2p5()
            .rounded(px(RADIUS_SM))
            // Opaque: the box floats over the rows, and their text must not show through.
            .bg(UiColors::tint(ui.elevated, 1.))
            .border_1()
            .border_color(ui.elevated_border)
            .shadow(ui::popover_shadow(ui))
            .font_family(theme::ui_font())
            .text_size(px(TEXT_SIZE))
            .text_color(ui.foreground)
            .child(file.render().size(px(14.)))
            .child(self.name.clone());
        motion::Appear::pop((0., 0.)).apply("file-tree-drag", preview)
    }
}

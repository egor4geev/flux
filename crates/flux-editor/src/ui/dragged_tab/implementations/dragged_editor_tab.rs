use gpui::prelude::*;
use gpui::{Context, Render, Window, div, px};

use flux_base::components::{self as ui, RADIUS_MD};
use flux_base::icons::file_icon;
use flux_base::motion;
use flux_base::theme::{self, Theme, UiColors};

use crate::ui::dragged_tab::DraggedEditorTab;

const TAB_HEIGHT: f32 = 30.;

impl Render for DraggedEditorTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let file = file_icon(&self.name, &ui);
        // Lifted off the strip: it grows in under the pointer.
        let preview = div()
            .flex()
            .items_center()
            .gap_2()
            .h(px(TAB_HEIGHT))
            .pl_2p5()
            .pr_3()
            .rounded(px(RADIUS_MD))
            // Opaque: the label floats over the tabs, and their text must not show through.
            .bg(UiColors::tint(ui.elevated, 1.))
            .border_1()
            .border_color(ui.elevated_border)
            .shadow(ui::popover_shadow(ui))
            .font_family(theme::ui_font())
            .text_size(px(theme::TEXT_MD))
            .text_color(ui.foreground)
            .child(file.render().size(px(14.)))
            .child(self.name.clone());
        motion::Appear::pop((0.5, 0.5)).apply("dragged-tab", preview)
    }
}

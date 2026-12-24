use gpui::prelude::*;
use gpui::{Context, Render, Window, div, px};

use crate::api::DraggedTerminal;
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, Theme, UiColors};
use flux_base::{components as ui, motion};

impl Render for DraggedTerminal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let label = div()
            .flex()
            .items_center()
            .gap_1p5()
            .h(px(26.))
            .px(px(9.))
            .rounded(px(ui::RADIUS_SM))
            // Opaque: the label floats over the tabs, and their text must not show through.
            .bg(UiColors::tint(ui.elevated, 1.))
            .border_1()
            .border_color(ui.elevated_border)
            .shadow(ui::popover_shadow(ui))
            .font_family(theme::ui_font())
            .text_size(px(12.))
            .text_color(ui.foreground)
            .child(icon(IconName::Terminal, ui.text_muted).size(px(14.)))
            .child(self.title.clone());
        // Lifted as the drag starts: it grows in under the pointer (the drag's preview is a new
        // view each time, so this plays once per drag).
        motion::Appear::pop((0.5, 0.5)).apply_from(
            "terminal-drag-lift",
            window.mouse_position(),
            label,
        )
    }
}

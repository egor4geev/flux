use gpui::prelude::*;
use gpui::{Context, Render, Window, div, px};

use crate::base::components::{self as ui, RADIUS_SM};
use crate::base::icons::icon_at;
use crate::base::theme::Theme;
use crate::frame::ui::launchpad::DraggedTool;

/// The button under the pointer while it is dragged.
impl Render for DraggedTool {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let metrics = ui::metrics(cx);
        div()
            .size(px(metrics.strip_button))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(RADIUS_SM))
            .bg(ui.elevated)
            .border_1()
            .border_color(ui.elevated_border)
            .shadow_md()
            .child(icon_at(self.icon.clone(), ui.foreground).size(px(metrics.strip_icon)))
    }
}

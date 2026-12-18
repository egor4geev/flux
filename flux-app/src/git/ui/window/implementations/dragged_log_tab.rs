use gpui::prelude::*;
use gpui::{Context, Render, Window, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::motion;
use crate::base::theme::{self, Theme};
use crate::git::ui::window::DraggedLogTab;

pub(in crate::git::ui::window) const TAB_HEIGHT: f32 = 26.;

impl Render for DraggedLogTab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let label = ui::popover(ui)
            .h(px(TAB_HEIGHT))
            .px_2()
            .flex()
            .items_center()
            .gap_1p5()
            .text_size(px(theme::TEXT_SM))
            .child(icon(IconName::History, ui.accent).size(px(13.)))
            .child(self.title.clone());
        // Lifted as the drag starts: it grows in under the pointer (the drag's preview is a new
        // view each time, so this plays once per drag).
        motion::Appear::pop((0.5, 0.5)).apply_from(
            "git-tab-drag-lift",
            window.mouse_position(),
            label,
        )
    }
}

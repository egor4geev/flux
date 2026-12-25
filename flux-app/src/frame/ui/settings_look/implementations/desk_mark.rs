use gpui::prelude::*;
use gpui::{Context, Render, SharedString, Window, div, px};

use crate::base::components as ui;
use crate::base::icons::icon_at;
use crate::base::theme::{self, Theme};
use crate::frame::ui::settings_look::DeskMark;

impl DeskMark {
    pub(in crate::frame::ui::settings_look) fn is_tool(&self) -> bool {
        self.icon.is_some()
    }

    /// The key of its focus: a tool and an indicator may have the same id.
    pub(in crate::frame::ui::settings_look) fn key(&self) -> SharedString {
        let kind = if self.is_tool() { "tool" } else { "status" };
        format!("{kind}:{}", self.id).into()
    }
}

/// What is under the pointer while it is dragged.
impl Render for DeskMark {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        div()
            .h(px(30.))
            .px(px(9.))
            .flex()
            .items_center()
            .gap_1p5()
            .rounded(px(ui::RADIUS_SM))
            .bg(ui.elevated)
            .border_1()
            .border_color(ui.elevated_border)
            .shadow_md()
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.foreground)
            .children(
                self.icon
                    .clone()
                    .map(|path| icon_at(path, ui.foreground).size(px(15.))),
            )
            .child(self.label.clone())
    }
}

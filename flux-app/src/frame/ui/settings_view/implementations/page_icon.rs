use gpui::prelude::*;
use gpui::{AnyElement, Hsla, px, svg};

use crate::base::icons::{self, icon};
use crate::base::theme::UiColors;
use crate::frame::ui::settings_view::PageIcon;

impl PageIcon {
    /// The icon `size` px high in `color`; an agent's mark keeps its own colors.
    pub(in crate::frame::ui::settings_view) fn render(
        &self,
        size: f32,
        color: Hsla,
        ui: UiColors,
    ) -> AnyElement {
        match self {
            PageIcon::Named(name) => icon(*name, color)
                .flex_none()
                .size(px(size))
                .into_any_element(),
            PageIcon::File(path) => svg()
                .path(path.clone())
                .flex_none()
                .size(px(size))
                .text_color(color)
                .into_any_element(),
            PageIcon::Agent(agent) => icons::agent_brand_icon(agent, size, ui),
        }
    }
}

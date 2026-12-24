use gpui::prelude::*;
use gpui::{Context, Render, Window, div, px};

use crate::ui::console::DraggedConsoleSession;
use flux_base::agent_registry;
use flux_base::components::{self as ui, RADIUS_MD};
use flux_base::icons::{IconName, icon};
use flux_base::motion::Appear;
use flux_base::theme::{self, Theme, UiColors};

const DRAG_LABEL_MAX_CHARS: usize = 28;

impl Render for DraggedConsoleSession {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let glyph = agent_registry::descriptor(&self.agent_id, cx)
            .map(|desc| flux_base::icons::agent_brand_icon(&desc, 13., ui))
            .unwrap_or_else(|| {
                icon(IconName::Agents, ui.dim)
                    .size(px(13.))
                    .into_any_element()
            });
        let pill = div()
            .flex()
            .items_center()
            .gap_1p5()
            .h(px(28.))
            .pl_2()
            .pr_2p5()
            .rounded(px(RADIUS_MD))
            .bg(UiColors::tint(ui.elevated, 1.))
            .border_1()
            .border_color(ui.elevated_border)
            .shadow(ui::popover_shadow(ui))
            .font_family(theme::ui_font())
            .text_size(px(theme::TEXT_SM + 0.5))
            .text_color(ui.foreground)
            .child(glyph)
            .child(crate::shorten(&self.title, DRAG_LABEL_MAX_CHARS));
        Appear::pop((0., 0.)).apply(("claude-console-drag", cx.entity_id().as_u64()), pill)
    }
}

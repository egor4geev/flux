use gpui::prelude::*;
use gpui::{Context, Render, Window, div, px};

use crate::agents::ui::chat::DraggedClaudeChat;
use crate::base::components::{self as ui, RADIUS_MD};
use crate::base::motion::Appear;
use crate::base::theme::{self, Theme, UiColors};

/// Long session titles are shortened in the middle in a dragged tab's label.
const DRAG_LABEL_MAX_CHARS: usize = 24;

impl Render for DraggedClaudeChat {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let desc = self.chat.read(cx).session().read(cx).descriptor().clone();
        let label = div()
            .flex()
            .items_center()
            .gap_1p5()
            .h(px(28.))
            .pl_2()
            .pr_2p5()
            .rounded(px(RADIUS_MD))
            // Opaque: the label floats over the tabs, and their text must not show through.
            .bg(UiColors::tint(ui.elevated, 1.))
            .border_1()
            .border_color(ui.elevated_border)
            .shadow(ui::popover_shadow(ui))
            .font_family(theme::UI_FONT)
            .text_size(px(theme::TEXT_MD))
            .text_color(ui.foreground)
            .child(crate::base::icons::agent_brand_icon(&desc, 13., ui))
            .child(crate::agents::shorten(&self.title, DRAG_LABEL_MAX_CHARS));
        // Lifted off the tabs: it grows out of its middle as the drag starts (each drag is a new
        // view). Dropped, it is simply gone — the tab is already in its place.
        Appear::pop((0.5, 0.5)).apply(("claude-chat-drag", cx.entity_id().as_u64()), label)
    }
}

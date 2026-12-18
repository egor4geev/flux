use gpui::prelude::*;
use gpui::{Context, IntoElement, Render, Window, div, px};

use crate::base::motion;
use crate::base::theme::{self, Theme};
use crate::base::ui::components::{RADIUS_SM, Tooltip, keys, popover_shadow};

/// A tooltip grows from this scale: less than a popover, it is small and quick.
const TOOLTIP_SCALE: f32 = 0.94;

impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        // gpui puts the tooltip at the mouse point; the offset moves it out from under the cursor.
        // It pops out of the corner by the pointer, once: a tooltip is made anew each time it shows.
        // Right after another one it shows at once and only fades in (gpui: `tooltip_handoff`).
        let appear = if self.handoff {
            motion::Appear::fade()
        } else {
            motion::Appear::pop((0., 0.)).scale(TOOLTIP_SCALE)
        };
        div().pl(px(10.)).pt(px(18.)).child(
            appear.apply(
                "tooltip",
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .rounded(px(RADIUS_SM))
                    .bg(ui.elevated)
                    .border_1()
                    .border_color(ui.elevated_border)
                    .shadow(popover_shadow(ui))
                    .font_family(theme::UI_FONT)
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.foreground)
                    .child(self.text.clone())
                    .children(self.keys.clone().map(|shortcut| keys(&shortcut, ui))),
            ),
        )
    }
}

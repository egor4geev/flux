use gpui::prelude::*;
use gpui::{Div, Hsla, SharedString, div, px};

use crate::ui::canvas::NodeChip;
use crate::ui::canvas::node_chips::chip_colors;
use flux_base::icons::{IconName, icon};
use flux_base::theme::UiColors;

/// The characters that fit into a chip on any card.
const SHORT_TEXT: usize = 26;

impl NodeChip {
    pub(super) fn new(text: impl Into<SharedString>) -> Self {
        Self {
            glyph: None,
            text: text.into(),
            tone: None,
        }
    }

    pub(super) fn glyph(mut self, glyph: IconName) -> Self {
        self.glyph = Some(glyph);
        self
    }

    pub(super) fn tone(mut self, tone: Hsla) -> Self {
        self.tone = Some(tone);
        self
    }

    pub(super) fn render(self, zoom: f32, ui: UiColors) -> Div {
        let (back, color) = chip_colors(self.tone, ui);
        div()
            .max_w_full()
            .min_w_0()
            .h(px(20. * zoom))
            .px(px(6. * zoom))
            .flex()
            .items_center()
            .gap(px(4. * zoom))
            .rounded(px(5. * zoom))
            .bg(back)
            .text_size(px(11. * zoom))
            .text_color(color)
            .children(
                self.glyph
                    .map(|glyph| icon(glyph, color).size(px(11. * zoom)).flex_none()),
            )
            // A short text is never cut: scaled down, it can come out a hair wider than measured.
            .child(if self.text.chars().count() > SHORT_TEXT {
                div().min_w_0().truncate().child(self.text)
            } else {
                div().flex_none().whitespace_nowrap().child(self.text)
            })
    }
}

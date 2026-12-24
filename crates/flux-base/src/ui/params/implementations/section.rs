use gpui::prelude::*;
use gpui::{AnyElement, App, FontWeight, IntoElement, SharedString, Window, div, px};

use crate::theme::{self, Theme};
use crate::ui::params::Section;

/// The distance between the cards of a section.
const CARD_GAP: f32 = 10.;

impl Section {
    /// A part of a page; without a heading, only what is in it.
    pub fn new(heading: impl Into<SharedString>) -> Self {
        Self {
            heading: heading.into(),
            side: Vec::new(),
            children: Vec::new(),
        }
    }

    /// At the right end of the heading: a link.
    pub fn side(mut self, side: impl IntoElement) -> Self {
        self.side.push(side.into_any_element());
        self
    }
}

impl ParentElement for Section {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Section {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let header = (!self.heading.is_empty() || !self.side.is_empty()).then(|| {
            div()
                .w_full()
                .flex()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(theme::TEXT_SM))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(ui.text_muted)
                        .child(self.heading),
                )
                .children(self.side)
        });
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(8.))
            .children(header)
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(CARD_GAP))
                    .children(self.children),
            )
    }
}

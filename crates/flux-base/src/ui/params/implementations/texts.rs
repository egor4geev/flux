//! Small texts of a page: a note under a card, a link, a text with the found words marked.

use gpui::prelude::*;
use gpui::{Div, ElementId, HighlightStyle, SharedString, Stateful, StyledText, div, px};

use crate::params::Query;
use crate::theme::{self, UiColors};

/// How strong the mark behind a found word is.
const MARK: f32 = 0.24;

/// A quiet explanation under a card.
pub fn note(text: impl Into<SharedString>, ui: UiColors) -> Div {
    div()
        .w_full()
        .px(px(2.))
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.text_muted)
        .child(text.into())
}

/// A quiet action in the accent color, beside a heading or in a note; the caller adds `on_click`.
pub fn link(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    ui: UiColors,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .whitespace_nowrap()
        .cursor_pointer()
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.accent_text)
        .hover(|link| link.underline())
        .child(label.into())
}

/// The text with the found words marked.
pub fn marked(text: impl Into<SharedString>, query: &Query, ui: UiColors) -> StyledText {
    let text = text.into();
    let style = HighlightStyle {
        background_color: Some(UiColors::tint(ui.accent, MARK)),
        ..Default::default()
    };
    let marks = query.marks(&text);
    StyledText::new(text).with_highlights(marks.into_iter().map(|range| (range, style)))
}

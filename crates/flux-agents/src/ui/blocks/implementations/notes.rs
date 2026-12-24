use std::ops::Range;

use gpui::prelude::*;
use gpui::{Div, FontWeight, HighlightStyle, Hsla, SharedString, StyledText, div, px};

use flux_base::components::RADIUS_XS;
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, UiColors};

/// A quiet line about what happened: "Allowed · cargo update", "The plan is approved".
pub(crate) fn note(
    glyph: IconName,
    color: Hsla,
    text: impl Into<SharedString>,
    ui: UiColors,
) -> Div {
    // As wide as its place: text measured by its own width would wrap at every letter.
    div()
        .w_full()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(8.))
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.text_muted)
        .child(icon(glyph, color).size(px(14.)))
        .child(div().flex_1().min_w_0().child(text.into()))
}

/// The command a permission is about, in the code's font.
pub(crate) fn code_line(text: impl Into<SharedString>, ui: UiColors) -> Div {
    div()
        .w_full()
        .min_w_0()
        .px(px(12.))
        .py(px(3.))
        .rounded(px(RADIUS_XS))
        .bg(ui.hover)
        .font_family(theme::code_font())
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.foreground)
        .child(text.into())
}

/// "Which profile? **Memory**": a question with its answer, as one text.
pub(crate) fn question_answer(
    question: &str,
    answer: &str,
    marks: Vec<(Range<usize>, HighlightStyle)>,
    ui: UiColors,
) -> StyledText {
    let start = question.len() + 2;
    let text = format!("{question}  {answer}");
    let strong = HighlightStyle {
        color: Some(ui.foreground),
        font_weight: Some(FontWeight::MEDIUM),
        ..Default::default()
    };
    let highlights: Vec<_> = marks
        .into_iter()
        .chain([(start..text.len(), strong)])
        .collect();
    StyledText::new(text).with_highlights(highlights)
}

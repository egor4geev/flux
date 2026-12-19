//! A note of the dialog (a commit's age is in `model::push`).

use gpui::prelude::*;
use gpui::{SharedString, div, px};

use crate::base::theme;

/// A quiet line of text in place of a list.
pub(crate) fn note(text: impl Into<SharedString>, ui: crate::base::theme::UiColors) -> gpui::Div {
    div()
        .px_3()
        .py_1p5()
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.dim)
        .child(text.into())
}

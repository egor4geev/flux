use std::time::Duration;

use gpui::prelude::*;
use gpui::{Animation, AnimationExt, AnyElement, div, px};

use crate::base::motion;
use crate::base::theme::UiColors;

/// A pulsing "search in progress" dot; with animations off, a still one.
pub(in crate::search::ui::project_search) fn pulse(ui: UiColors) -> AnyElement {
    let dot = div().flex_none().size(px(7.)).rounded(px(4.)).bg(ui.accent);
    if !motion::enabled() {
        return dot.into_any_element();
    }
    dot.with_animation(
        "searching",
        Animation::new(Duration::from_millis(900)).repeat(),
        |dot, delta| dot.opacity(0.3 + 0.7 * (1. - (2. * delta - 1.).abs())),
    )
    .into_any_element()
}

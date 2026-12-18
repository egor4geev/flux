use std::time::Duration;

use gpui::prelude::*;
use gpui::{Animation, AnimationExt as _, AnyElement, div, px};

use crate::base::theme::UiColors;

/// A pulsing dot while waiting for sign-in.
pub(in crate::welcome::ui::claude) fn busy_dot(id: &'static str, ui: UiColors) -> AnyElement {
    let dot = div().flex_none().size(px(8.)).rounded(px(4.)).bg(ui.accent);
    if !crate::base::motion::enabled() {
        return dot.into_any_element();
    }
    dot.with_animation(
        id,
        Animation::new(Duration::from_millis(900)).repeat(),
        |dot, delta| dot.opacity(0.3 + 0.7 * (1. - (2. * delta - 1.).abs())),
    )
    .into_any_element()
}

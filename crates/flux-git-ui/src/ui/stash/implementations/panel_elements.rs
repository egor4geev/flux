//! Small elements of the panel: a node's chevron.

use gpui::prelude::*;
use gpui::{div, px};

use flux_base::icons;
use flux_base::theme::UiColors;

pub(in crate::ui::stash) const CHEVRON_WIDTH: f32 = 16.;

const CHEVRON_SIZE: f32 = 12.;

/// A node's chevron: right when closed, down when open, turning in between (`openness` 0 → 1,
/// [`Disclosure::chevron`]); for a file, an empty column.
///
/// [`Disclosure::chevron`]: flux_base::motion::Disclosure::chevron
pub(in crate::ui::stash) fn chevron(
    expandable: bool,
    openness: f32,
    ui: UiColors,
) -> impl IntoElement {
    div()
        .flex_none()
        .w(px(CHEVRON_WIDTH))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .children(expandable.then(|| icons::chevron(openness, ui.dim).size(px(CHEVRON_SIZE))))
}

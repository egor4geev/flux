//! Small elements of the panel: a node's chevron, a link, a tab's underline.

use gpui::prelude::*;
use gpui::{Div, div, px};

use crate::base::components::RADIUS_SM;
use crate::base::icons;
use crate::base::theme::UiColors;
use crate::git::ui::commit::panel::CHEVRON_WIDTH;

const CHEVRON_SIZE: f32 = 12.;

/// A node's chevron: right when collapsed, down when expanded, turning in between (`openness`
/// 0 → 1, [`Disclosure::chevron`]); for a file, an empty column.
///
/// [`Disclosure::chevron`]: crate::base::motion::Disclosure::chevron
pub(in crate::git::ui::commit::panel) fn chevron(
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

/// A link-like button: colored text, a backdrop on hover (the banner's actions).
pub(in crate::git::ui::commit::panel) fn link(
    id: impl Into<gpui::ElementId>,
    label: &str,
    color: gpui::Hsla,
    ui: UiColors,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .px_1()
        .rounded(px(RADIUS_SM))
        .cursor_pointer()
        .text_color(color)
        .hover(move |style| style.bg(ui.hover))
        .child(label.to_string())
}

/// The accent line under the active tab.
pub(in crate::git::ui::commit::panel) fn tab_underline(ui: UiColors) -> Div {
    div()
        .absolute()
        .bottom(px(7.))
        .h(px(2.))
        .rounded(px(1.))
        .bg(ui.accent)
}

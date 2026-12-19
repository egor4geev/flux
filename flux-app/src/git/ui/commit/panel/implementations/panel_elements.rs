//! Small elements of the panel: a node's chevron, a link, a tab's underline, a row's body with the
//! selection's backdrop.

use gpui::prelude::*;
use gpui::{AnyElement, Div, div, px};

use crate::base::components::RADIUS_SM;
use crate::base::icons;
use crate::base::motion::{self, TransitionExt};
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

/// A row's body with the selection's backdrop: the focused list's color, or the inactive one.
/// Keyed by the row (`id`) and its selection, the color fades when only the focus changes — the
/// list gaining or losing it ([`motion::FADE`]); a selection moved to another row is there at once.
/// Unselected, the body is left as it is. The stash tab's rows use it too.
pub(crate) fn selection(
    body: gpui::Stateful<Div>,
    id: impl Into<gpui::ElementId>,
    selected: bool,
    focused: bool,
    ui: UiColors,
) -> AnyElement {
    if !selected {
        return body.into_any_element();
    }
    let color = if focused {
        ui.list_selected
    } else {
        ui.list_selected_inactive
    };
    body.with_transition(id, color, motion::FADE, |body, color| body.bg(color))
        .into_any_element()
}

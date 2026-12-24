//! The backdrop of a selected row, for the lists that aren't on `ui::rows` yet.

use gpui::prelude::*;
use gpui::{AnyElement, Div};

use flux_base::motion::{self, TransitionExt};
use flux_base::theme::UiColors;

/// Rows are inset from the island's edges.
pub(in crate::ui::commit::panel) const ROW_INSET: f32 = 6.;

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

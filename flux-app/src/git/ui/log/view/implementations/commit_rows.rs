//! The rows of commits: the selection's background, the font (rows that moved and new commits are in
//! `model::log::view`).

use gpui::prelude::*;
use gpui::{AnyElement, ElementId, FontWeight};

use crate::base::motion::{self, TransitionExt};
use crate::base::theme::{self, UiColors};

/// A selected row's background, [`motion::FADE`]-ing between the focused and the unfocused list's
/// colors as focus leaves and comes back. `id` names the row's item (a commit, a path) and is
/// drawn only while it is selected: a selection moved to another row shows there at once.
pub(crate) fn selected_bg<E: Styled + IntoElement + 'static>(
    row: E,
    id: impl Into<ElementId>,
    focused: bool,
    ui: UiColors,
) -> AnyElement {
    let color = if focused {
        ui.list_selected
    } else {
        ui.list_selected_inactive
    };
    row.with_transition(id, color, motion::FADE, |row, color| row.bg(color))
        .into_any_element()
}

/// The font of a commit's summary in its row: the UI font, a little heavier for HEAD.
pub(in crate::git::ui::log::view) fn summary_font(head: bool) -> gpui::Font {
    let mut summary = gpui::font(theme::UI_FONT);
    if head {
        summary.weight = FontWeight::MEDIUM;
    }
    summary
}

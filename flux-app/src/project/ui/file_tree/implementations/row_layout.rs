use gpui::prelude::*;
use gpui::{Div, Stateful, div, px};

use crate::base::components::RADIUS_SM;
use crate::base::icons::{self, ICON_SIZE, folder_icon};
use crate::base::motion;
use crate::base::theme::UiColors;

pub(in crate::project::ui::file_tree) const ROW_HEIGHT: f32 = 26.;

/// Rows are inset from the island's edges; the highlight is a rounded box inside the row.
pub(in crate::project::ui::file_tree) const ROW_INSET: f32 = 6.;

/// Left inset of the box, and the indent per nesting level.
pub(in crate::project::ui::file_tree) const ROW_PADDING: f32 = 6.;

const INDENT: f32 = 14.;

/// Chevron column: it is empty for files, so icons and names line up with those of directories. The
/// indent guide runs through its middle.
const CHEVRON_WIDTH: f32 = 16.;

const CHEVRON_SIZE: f32 = 12.;

/// Gaps: chevron to icon, icon to name.
const ICON_GAP: f32 = 2.;

pub(in crate::project::ui::file_tree) const NAME_GAP: f32 = 6.;

/// Icon opacity in a muted row (excluded by .gitignore, or cut).
pub(in crate::project::ui::file_tree) const MUTED_ICON_ALPHA: f32 = 0.45;

/// Row hover group: the box is highlighted when the mouse is over the row, including its insets.
pub(in crate::project::ui::file_tree) const ROW_GROUP: &str = "file-tree-row";

/// A full-width list row inset from the island's edges; the highlight belongs to the box inside it.
pub(in crate::project::ui::file_tree) fn row_shell(list_index: usize) -> Stateful<Div> {
    div()
        .id(list_index)
        .group(ROW_GROUP)
        .h(px(ROW_HEIGHT))
        .w_full()
        .px(px(ROW_INSET))
        .whitespace_nowrap()
}

/// Row box: indent guides, chevron (`None`, an empty column, for a file), icon. The caller adds
/// the name or the edit field.
pub(in crate::project::ui::file_tree) fn row_body(
    depth: usize,
    chevron: Option<f32>,
    icon: Div,
    ui: UiColors,
) -> Div {
    div()
        .size_full()
        .flex()
        .items_center()
        .pr_2()
        .rounded(px(RADIUS_SM))
        .child(indent_guides(depth, ui))
        .child(chevron_column(chevron, ui))
        .child(icon.ml(px(ICON_GAP)))
}

/// A directory's icon as its chevron turns (`openness`, 0 closed → 1 open): the closed folder
/// crossfades into the open one, and back.
pub(in crate::project::ui::file_tree) fn folder_icon_turning(
    openness: f32,
    muted: bool,
    ui: &UiColors,
) -> Div {
    let icon = |open: bool| {
        let mut icon = folder_icon(open, ui);
        if muted {
            icon.color = UiColors::tint(icon.color, MUTED_ICON_ALPHA);
        }
        icon.render()
    };
    // Each one eases out where the other comes in: no dip in the middle.
    let (closed, open) = (1. - openness * openness, 1. - (1. - openness).powi(2));
    div()
        .relative()
        .flex_none()
        .size(px(ICON_SIZE))
        .child(icon(false).opacity(closed))
        .child(icon(true).absolute().top_0().left_0().opacity(open))
}

/// A row as the rows reflow: `shift` rows off its place (gliding to it), `unfold` of the way in
/// (0 → 1: it fades in and drops into place, [`motion::unfold_style`]) with `cover` of it (0 → 1)
/// still under the rows below sliding away. In place, the row is left as it is.
pub(in crate::project::ui::file_tree) fn reflow_style<E: Styled>(
    element: E,
    unfold: f32,
    shift: f32,
    cover: f32,
) -> E {
    let mut element = element;
    let mut y = shift * ROW_HEIGHT;
    if unfold < 1. || cover > 0. {
        element = element.opacity((unfold * 1.6).min(1.) * (1. - cover));
        y -= motion::UNFOLD_DROP * (1. - unfold);
    }
    if y != 0. {
        element = element.transform_translate(px(0.), px(y));
    }
    element
}

/// Nesting indent with thin guides: one line per ancestor level, in the middle of the chevron
/// column of that level's directory.
fn indent_guides(depth: usize, ui: UiColors) -> impl IntoElement {
    div()
        .flex_none()
        .h_full()
        .pl(px(ROW_PADDING))
        .flex()
        .children((0..depth).map(move |_| {
            div()
                .flex_none()
                .w(px(INDENT))
                .h_full()
                .pl(px(CHEVRON_WIDTH / 2. - 0.5))
                .child(div().w(px(1.)).h_full().bg(ui.divider))
        }))
}

/// Directory chevron, `openness` of the way from collapsed (pointing right) to expanded (down) —
/// in between while it turns; for a file (`None`), an empty column of the same width.
fn chevron_column(openness: Option<f32>, ui: UiColors) -> impl IntoElement {
    div()
        .flex_none()
        .w(px(CHEVRON_WIDTH))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .children(openness.map(|openness| icons::chevron(openness, ui.dim).size(px(CHEVRON_SIZE))))
}

/// Highlight for the root as a drop target: a rounded box inset from the island's edges.
pub(in crate::project::ui::file_tree) fn drop_overlay(ui: UiColors) -> Div {
    div()
        .absolute()
        .left(px(ROW_INSET))
        .right(px(ROW_INSET))
        .rounded(px(RADIUS_SM))
        .bg(ui.drop_target)
}

/// Where the name starts in a row at nesting depth `depth`, measured from the left edge of the
/// list: the ⇧F10 menu is placed under the selected row's name.
pub(in crate::project::ui::file_tree) fn name_offset(depth: usize) -> f32 {
    ROW_INSET
        + ROW_PADDING
        + depth as f32 * INDENT
        + CHEVRON_WIDTH
        + ICON_GAP
        + ICON_SIZE
        + NAME_GAP
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_line_up_with_nesting() {
        assert_eq!(name_offset(1) - name_offset(0), INDENT);
        // The name is to the right of the icon, and the icon is to the right of the chevron column.
        assert!(name_offset(0) > ROW_INSET + ROW_PADDING + CHEVRON_WIDTH + ICON_SIZE);
    }
}

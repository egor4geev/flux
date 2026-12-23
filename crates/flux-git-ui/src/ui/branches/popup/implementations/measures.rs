//! The measures of the branches popup: where it opens, how tall its list is, where a submenu goes.

use gpui::{Pixels, Point, Size, Window, point, px};

use crate::ui::branches::popup::{BranchesPopup, Side};
use flux_base::components::{GAP, TITLE_BAR_HEIGHT};

/// The width of the popover, and the narrowest it gets in a small window.
pub const WIDTH: f32 = 372.;

pub(in crate::ui::branches::popup) const HEADER_HEIGHT: f32 = 44.;

pub(in crate::ui::branches::popup) const FOOTER_HEIGHT: f32 = 35.;

/// Rows are inset from the popover's edges; the list from the header and the footer.
pub(in crate::ui::branches::popup) const LIST_INSET: f32 = 6.;

/// What goes around the list: the header, the footer, their lines, the insets, the border.
const CHROME: f32 = HEADER_HEIGHT + FOOTER_HEIGHT + 2. + 2. * LIST_INSET + 2.;

/// The popup is not taller, however tall the window is.
const MAX_HEIGHT: f32 = 665.;

/// The list keeps this much even where the window has less room for it.
const MIN_LIST: f32 = 90.;

/// The submenu: its narrowest and widest, its distance from the popover, its inset.
pub(in crate::ui::branches::popup) const SUBMENU_MIN_WIDTH: f32 = 240.;

pub(in crate::ui::branches::popup) const SUBMENU_MAX_WIDTH: f32 = 425.;

pub(in crate::ui::branches::popup) const SUBMENU_GAP: f32 = 4.;

pub(in crate::ui::branches::popup) const SUBMENU_PADDING: f32 = 5.;

/// The room beside the popup that most submenus fit in.
const SUBMENU_ROOM: f32 = 310.;

/// The height a popup opened low in the window asks for: a remote branch's submenu fits in it.
const COMFORTABLE_HEIGHT: f32 = 440.;

/// Where the popup opens for a wanted point: moved left and up so that a submenu fits beside it,
/// as far as the window has room.
pub fn place(anchor: Point<Pixels>, viewport: Size<Pixels>) -> Point<Pixels> {
    let beside = viewport.width - px(WIDTH + SUBMENU_GAP + SUBMENU_ROOM + GAP);
    let within = viewport.width - px(WIDTH + GAP);
    let right = if beside >= px(GAP) { beside } else { within };
    let bottom = viewport.height - px(COMFORTABLE_HEIGHT + GAP);
    point(
        anchor.x.min(right).max(px(GAP)),
        anchor.y.min(bottom.max(px(TITLE_BAR_HEIGHT).min(anchor.y))),
    )
}

/// The popover's width in a window.
pub(in crate::ui::branches::popup) fn popup_width(viewport: Size<Pixels>) -> Pixels {
    px(WIDTH).min(viewport.width - px(2. * GAP))
}

/// The list's height: its rows, as far as the window has room under the popup's top. `extra` — what
/// else is above the list.
pub(in crate::ui::branches::popup) fn list_height(
    rows: usize,
    row: f32,
    top: Pixels,
    extra: f32,
    viewport: Size<Pixels>,
) -> Pixels {
    let room = (viewport.height - top - px(GAP)).min(px(MAX_HEIGHT)) - px(CHROME + extra);
    px(rows.max(1) as f32 * row).min(room.max(px(MIN_LIST)))
}

/// The submenu's side for a popup that ends at `right`.
fn side(right: Pixels, viewport: Size<Pixels>) -> Side {
    if submenu_room(right, viewport) >= px(SUBMENU_MIN_WIDTH) {
        Side::Right
    } else {
        Side::Over
    }
}

/// The room to the right of a popup that ends at `right`.
pub(in crate::ui::branches::popup) fn submenu_room(
    right: Pixels,
    viewport: Size<Pixels>,
) -> Pixels {
    viewport.width - right - px(SUBMENU_GAP + GAP)
}

/// How far under the popup's top a submenu `height` tall starts: level with its row at `row`, but
/// not beyond the window's bottom, `room` below the popup's top.
pub(in crate::ui::branches::popup) fn submenu_top(
    row: Pixels,
    height: Pixels,
    room: Pixels,
) -> Pixels {
    (row - px(SUBMENU_PADDING + 1.))
        .min(room - height)
        .max(px(0.))
}

impl BranchesPopup {
    /// Where a submenu opens in this window.
    pub(in crate::ui::branches::popup) fn side(&self, window: &Window) -> Side {
        let viewport = window.viewport_size();
        let right = self
            .placement
            .popup
            .get()
            .map_or(self.anchor.x + popup_width(viewport), |popup| popup.right());
        side(right, viewport)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::size;

    #[test]
    fn a_popup_leaves_room_for_a_submenu() {
        let window = size(px(1240.), px(820.));
        // Under the branch in the title bar: where it is asked to be.
        let chip = point(px(220.), px(44.));
        assert_eq!(place(chip, window), chip);
        // At the right or the bottom edge: moved away from it.
        let moved = place(point(px(1100.), px(790.)), window);
        assert_eq!(side(moved.x + px(WIDTH), window), Side::Right);
        assert!(submenu_room(moved.x + px(WIDTH), window) >= px(SUBMENU_ROOM));
        assert_eq!(moved.y, px(820. - COMFORTABLE_HEIGHT - GAP));
        // A window with no room beside the popup: the popup stays inside it.
        let narrow = size(px(620.), px(410.));
        let moved = place(point(px(500.), px(300.)), narrow);
        assert_eq!(moved.x, px(620. - WIDTH - GAP));
        assert_eq!(side(moved.x + px(WIDTH), narrow), Side::Over);
        assert_eq!(place(point(px(200.), px(44.)), narrow).y, px(44.));
    }

    #[test]
    fn the_list_is_as_tall_as_its_rows_until_the_window_ends() {
        let window = size(px(1240.), px(820.));
        assert_eq!(list_height(5, 30., px(44.), 0., window), px(150.));
        assert_eq!(list_height(0, 30., px(44.), 0., window), px(30.));
        let tall = list_height(100, 30., px(44.), 0., window);
        assert_eq!(tall, px(MAX_HEIGHT - CHROME));
        let low = list_height(100, 30., px(400.), 0., window);
        assert_eq!(low, px(820. - 400. - GAP - CHROME));
        assert_eq!(list_height(100, 30., px(400.), 40., window), low - px(40.));
        assert_eq!(list_height(100, 30., px(800.), 0., window), px(MIN_LIST));
    }

    #[test]
    fn a_submenu_is_level_with_its_row_and_inside_the_window() {
        assert_eq!(submenu_top(px(100.), px(200.), px(700.)), px(94.));
        assert_eq!(submenu_top(px(600.), px(200.), px(700.)), px(500.));
        assert_eq!(submenu_top(px(600.), px(900.), px(700.)), px(0.));
    }
}

use gpui::{Pixels, Point};

use crate::ui::gallery::enums::gallery_menu_item::GalleryMenuItem;
use crate::ui::gallery::enums::gallery_menu_kind::GalleryMenuKind;

/// State of an open filter or viewer action dropdown menu.
pub(in crate::ui::gallery) struct GalleryMenuState {
    pub kind: GalleryMenuKind,
    pub position: Point<Pixels>,
    pub open_upward: bool,
    pub items: Vec<GalleryMenuItem>,
    pub selected: Option<usize>,
}

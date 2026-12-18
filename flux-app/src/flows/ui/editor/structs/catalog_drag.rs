use gpui::{Hsla, Pixels, Point};

use crate::base::icons::IconName;

/// Active drag-and-drop of a block from the left sidebar "Blocks" tab onto the canvas.
#[derive(Debug, Clone)]
pub(in crate::flows::ui) struct CatalogDrag {
    pub item_id: String,
    pub title: String,
    pub source: String,
    pub icon: IconName,
    pub color: Hsla,
    pub start_window: Point<Pixels>,
    pub cursor_window: Point<Pixels>,
    pub moved: bool,
}

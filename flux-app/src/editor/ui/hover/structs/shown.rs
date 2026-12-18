use std::rc::Rc;

use gpui::{Corner, Pixels, Point};

use crate::editor::ui::hover::Content;

/// The popup as drawn: its content and its place.
#[derive(Clone)]
pub(in crate::editor::ui::hover) struct Shown {
    pub(in crate::editor::ui::hover) content: Rc<Content>,
    pub(in crate::editor::ui::hover) corner: Corner,
    pub(in crate::editor::ui::hover) position: Point<Pixels>,
    pub(in crate::editor::ui::hover) max_height: Pixels,
}

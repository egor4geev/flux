use std::rc::Rc;

use gpui::{Corner, Pixels, Point};

use crate::ui::hover::Content;

/// The popup as drawn: its content and its place.
#[derive(Clone)]
pub(in crate::ui::hover) struct Shown {
    pub(in crate::ui::hover) content: Rc<Content>,
    pub(in crate::ui::hover) corner: Corner,
    pub(in crate::ui::hover) position: Point<Pixels>,
    pub(in crate::ui::hover) max_height: Pixels,
}

use gpui::{Hsla, Pixels, Point};

use crate::terminal::ui::element::DecorationKind;

/// A line under or through text: an underline style or a strike-through.
pub(in crate::terminal::ui::element) struct Decoration {
    pub(in crate::terminal::ui::element) origin: Point<Pixels>,
    pub(in crate::terminal::ui::element) width: Pixels,
    pub(in crate::terminal::ui::element) color: Hsla,
    pub(in crate::terminal::ui::element) kind: DecorationKind,
}

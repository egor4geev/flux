use gpui::{Hsla, Pixels, Point};

use crate::ui::element::DecorationKind;

/// A line under or through text: an underline style or a strike-through.
pub(in crate::ui::element) struct Decoration {
    pub(in crate::ui::element) origin: Point<Pixels>,
    pub(in crate::ui::element) width: Pixels,
    pub(in crate::ui::element) color: Hsla,
    pub(in crate::ui::element) kind: DecorationKind,
}

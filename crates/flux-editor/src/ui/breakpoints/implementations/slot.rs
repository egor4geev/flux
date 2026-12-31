//! The place of breakpoints before the line numbers. Its measures are those of 13 px code and grow
//! with the font.

use flux_base::theme;
use gpui::{Bounds, Pixels, point, px, size};

use crate::Editor;
use crate::element::LayoutCache;
use crate::ui::element::gutter;

/// The code size the measures are for.
const CODE: f32 = 13.;

/// Before the place: the stripe of Git's changes.
const LEAD: f32 = 6.;

/// The place itself.
pub(in crate::ui::breakpoints) const PLACE: f32 = 20.;

/// How much larger than the measures everything here is.
pub(in crate::ui) fn scale() -> f32 {
    theme::font_size() / CODE
}

/// From the gutter's left edge to the numbers, in a text that may have breakpoints. It has the place
/// all the time, so that the text stays where it is when they come and go; the others don't have it
/// at all, nor do the sides of a diff.
pub(in crate::ui) fn slot_width(editor: &Editor) -> Option<Pixels> {
    let none = editor.debug.breakpoints.is_none()
        || editor.preview
        || editor.message.is_some()
        || editor.is_hosted();
    (!none).then(|| px((LEAD + PLACE) * scale()))
}

/// How far a click on the stripe of Git's changes may reach: up to the breakpoints. `None` — nothing
/// is there.
pub(in crate::ui) fn stripe_room(editor: &Editor) -> Option<Pixels> {
    slot_width(editor).map(|_| px(LEAD * scale()))
}

/// The place, as high as the view.
pub(in crate::ui::breakpoints) fn slot_bounds(
    editor: &Editor,
    layout: &LayoutCache,
    em: Pixels,
) -> Option<Bounds<Pixels>> {
    slot_width(editor)?;
    let text = layout.text_bounds;
    let left = text.left() - gutter::width(editor, em) + px(LEAD * scale());
    Some(Bounds::new(
        point(left, text.top()),
        size(px(PLACE * scale()), text.size.height),
    ))
}

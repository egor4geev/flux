use gpui::{PaintQuad, Pixels, Point, ShapedLine};

use crate::terminal::ui::element::{Composition, CursorGlyph, Decoration, TerminalLayout};

pub struct PrepaintState {
    pub(in crate::terminal::ui::element) layout: TerminalLayout,
    /// Cell backgrounds, then the selection and the search matches: all under the text.
    pub(in crate::terminal::ui::element) backgrounds: Vec<PaintQuad>,
    /// Text runs with their origins.
    pub(in crate::terminal::ui::element) runs: Vec<(Point<Pixels>, ShapedLine)>,
    pub(in crate::terminal::ui::element) decorations: Vec<Decoration>,
    pub(in crate::terminal::ui::element) cursor: Option<PaintQuad>,
    pub(in crate::terminal::ui::element) cursor_glyph: Option<CursorGlyph>,
    pub(in crate::terminal::ui::element) composition: Option<Composition>,
    pub(in crate::terminal::ui::element) scroll_thumb: Option<PaintQuad>,
}

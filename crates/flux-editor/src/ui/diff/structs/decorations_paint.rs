use gpui::PaintQuad;

/// The quads of the visible decorations.
#[derive(Default)]
pub struct DecorationsPaint {
    pub(in crate::ui::diff) lines: Vec<PaintQuad>,
    pub(in crate::ui::diff) words: Vec<PaintQuad>,
    /// Over the text.
    pub(in crate::ui::diff) veils: Vec<PaintQuad>,
}

use gpui::PaintQuad;

/// The quads of the visible decorations.
#[derive(Default)]
pub struct DecorationsPaint {
    pub(in crate::editor::ui::diff) lines: Vec<PaintQuad>,
    pub(in crate::editor::ui::diff) words: Vec<PaintQuad>,
}

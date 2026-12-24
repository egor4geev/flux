use gpui::Hsla;

/// Where a block is drawn: on the page or inside a quote.
#[derive(Clone, Copy)]
pub(in crate::ui::markdown_preview) struct Place {
    /// The block of the page it is in.
    pub(in crate::ui::markdown_preview) item: usize,
    /// The base of its elements' ids, unique within that block.
    pub(in crate::ui::markdown_preview) id: u64,
    /// The width it has.
    pub(in crate::ui::markdown_preview) room: f32,
    /// The color of its text: quieter in a quote.
    pub(in crate::ui::markdown_preview) color: Hsla,
}

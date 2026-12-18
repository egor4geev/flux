/// A scroll offset as a place in the text — a line, a row of it, the pixels into that row — to put
/// it back on the same line once the rows change (or once the line moved: a reload keeps the line
/// at the top of the view where it is).
pub(crate) struct Anchor {
    pub(crate) line: usize,
    pub(in crate::editor::model::wrap) into: usize,
    pub(in crate::editor::model::wrap) fraction: f32,
}

/// The widths of the log's columns in the room it has, in pixels: 0 — the column isn't shown. The commits take the rest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LogColumns {
    /// The tree of branches.
    pub(crate) tree: f32,
    pub(crate) details: f32,
    pub(crate) author: f32,
    pub(crate) date: f32,
    pub(crate) search: f32,
    /// The filters have their little arrows.
    pub(crate) arrows: bool,
}

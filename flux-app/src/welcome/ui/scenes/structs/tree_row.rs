use gpui::Hsla;

/// A row of [`tree`](crate::welcome::ui::scenes::tree).
#[derive(Debug, Clone, Copy)]
pub struct TreeRow<'a> {
    pub depth: usize,
    pub name: &'a str,
    /// A folder, and whether it is open; `None` — a file.
    pub folder: Option<bool>,
    pub selected: bool,
    /// The name's color (a file changed in git); `None` — the text color.
    pub color: Option<Hsla>,
}

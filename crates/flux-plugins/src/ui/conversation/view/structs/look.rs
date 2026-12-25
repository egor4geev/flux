use crate::base::markdown::Block;
use crate::base::selection::Collect;
use crate::base::theme::UiColors;

/// How a message is drawn in its place.
pub(in crate::ui::conversation::view) struct Look<'a> {
    pub(in crate::ui::conversation::view) ui: UiColors,
    /// The column's width.
    pub(in crate::ui::conversation::view) column: f32,
    pub(in crate::ui::conversation::view) first_of_run: bool,
    /// Revealed: how far its mark has faded (0–1).
    pub(in crate::ui::conversation::view) marked: Option<f32>,
    /// Its code blocks, by their parts.
    pub(in crate::ui::conversation::view) codes: &'a [(usize, Vec<Block>)],
    /// The selection in its texts, and where they are laid out.
    pub(in crate::ui::conversation::view) select: &'a Collect,
}

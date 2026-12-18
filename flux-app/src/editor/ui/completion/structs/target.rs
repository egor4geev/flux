use flux_core::{Rope, Selection};

use crate::editor::ui::completion::Origin;

/// Where an accepted item goes.
pub(in crate::editor::ui::completion) struct Target<'a> {
    pub(in crate::editor::ui::completion) text: &'a Rope,
    pub(in crate::editor::ui::completion) selection: &'a Selection,
    /// Start of the completed word, in current coordinates.
    pub(in crate::editor::ui::completion) word_start: usize,
    /// The text the item's edits refer to, and the changes since.
    pub(in crate::editor::ui::completion) origin: &'a Origin,
    pub(in crate::editor::ui::completion) line_ending: &'a str,
}

use flux_core::{Rope, Selection};

use crate::editor::model::completion::Origin;

/// Where an accepted item goes.
pub(in crate::editor) struct Target<'a> {
    pub(in crate::editor) text: &'a Rope,
    pub(in crate::editor) selection: &'a Selection,
    /// Start of the completed word, in current coordinates.
    pub(in crate::editor) word_start: usize,
    /// The text the item's edits refer to, and the changes since.
    pub(in crate::editor) origin: &'a Origin,
    pub(in crate::editor) line_ending: &'a str,
}

use flux_core::{Rope, Selection};

use crate::model::completion::Origin;

/// Where an accepted item goes.
pub struct Target<'a> {
    pub(crate) text: &'a Rope,
    pub(crate) selection: &'a Selection,
    /// Start of the completed word, in current coordinates.
    pub(crate) word_start: usize,
    /// The text the item's edits refer to, and the changes since.
    pub(crate) origin: &'a Origin,
    /// One indentation level of the document (spaces or `"\t"`), used to expand `\t` in snippets.
    pub(crate) indent_unit: &'a str,
    pub(crate) line_ending: &'a str,
}

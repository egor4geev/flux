#[cfg(doc)]
use crate::model::fuzzy::match_file_names;

/// A file found by its name ([`match_file_names`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameMatch {
    /// The index of the path in the input list.
    pub index: usize,
    /// The higher, the better the match.
    pub score: u32,
    /// Matched characters: `char` indices into the whole path, ascending, without duplicates.
    pub positions: Vec<usize>,
}

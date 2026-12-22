/// A list item's match against the query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FuzzyMatch {
    /// The index of the item in the input list.
    pub index: usize,
    /// The higher, the better the match.
    pub score: u32,
    /// Matched characters: `char` indices into the item's string, ascending, without duplicates.
    pub positions: Vec<usize>,
}

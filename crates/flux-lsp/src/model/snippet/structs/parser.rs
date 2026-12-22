use std::ops::Range;

pub(in crate::model::snippet) struct Parser {
    pub(in crate::model::snippet) chars: Vec<char>,
    pub(in crate::model::snippet) pos: usize,
    pub(in crate::model::snippet) text: String,
    /// Length of `text` in characters.
    pub(in crate::model::snippet) len: usize,
    pub(in crate::model::snippet) stops: Vec<(u32, Range<usize>)>,
}

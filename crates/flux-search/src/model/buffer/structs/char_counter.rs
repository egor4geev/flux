/// Converts byte offsets to character indices. The offsets must be in ascending order, so the whole
/// pass costs O(n).
pub(crate) struct CharCounter<'a> {
    pub(in crate::model::buffer) text: &'a str,
    pub(in crate::model::buffer) byte: usize,
    pub(in crate::model::buffer) chars: usize,
}

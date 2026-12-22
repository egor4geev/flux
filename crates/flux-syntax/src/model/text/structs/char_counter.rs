use flux_core::Rope;

/// Converts non-decreasing byte offsets into character counts from a starting point: one pass over
/// the visible text instead of `byte_to_char` (a descent through the rope tree) for every span
/// boundary.
pub(crate) struct CharCounter<'a> {
    pub(in crate::model::text) text: &'a Rope,
    pub(in crate::model::text) chunk: &'a [u8],
    pub(in crate::model::text) chunk_start: usize,
    pub(in crate::model::text) byte: usize,
    pub(in crate::model::text) chars: usize,
}

use std::ops::Range;

/// The matches of the query in the document.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BufferMatches {
    /// Character ranges: ascending, non-overlapping, non-empty.
    pub ranges: Vec<Range<usize>>,
    /// There are more matches than [`MAX_BUFFER_MATCHES`](crate::MAX_BUFFER_MATCHES); only the first ones were collected.
    pub truncated: bool,
}

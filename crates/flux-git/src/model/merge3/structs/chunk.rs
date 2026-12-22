use std::ops::Range;

use crate::model::merge3::ChunkKind;

/// A changed region: lines of the base, ours and theirs (zero-based, half-open). An empty base
/// range is an insertion before that base line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    pub base: Range<u32>,
    pub ours: Range<u32>,
    pub theirs: Range<u32>,
    pub kind: ChunkKind,
}

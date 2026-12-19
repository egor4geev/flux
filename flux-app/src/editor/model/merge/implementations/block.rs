use std::ops::Range;

use flux_git::{Chunk, ChunkKind};

use crate::editor::model::merge::{Block, Side, Take};

impl Block {
    pub(in crate::editor::model::merge) fn new(chunk: Chunk, result: Range<u32>) -> Self {
        // Non-conflicting changes are in the result from the start.
        let (left, right, order) = match chunk.kind {
            ChunkKind::Ours => (Take::Applied, Take::Ignored, vec![Side::Left]),
            ChunkKind::Theirs => (Take::Ignored, Take::Applied, vec![Side::Right]),
            ChunkKind::Both => (Take::Applied, Take::Applied, vec![Side::Left]),
            ChunkKind::Conflict => (Take::Pending, Take::Pending, Vec::new()),
        };
        Self {
            chunk,
            result,
            left,
            right,
            order,
            merged: None,
        }
    }

    pub fn is_conflict(&self) -> bool {
        self.chunk.kind == ChunkKind::Conflict
    }

    /// A conflict that still needs a decision.
    pub fn pending(&self) -> bool {
        self.is_conflict() && (self.left == Take::Pending || self.right == Take::Pending)
    }

    /// Whether the side changed these lines (a band joins them to the result).
    pub fn changed_on(&self, side: Side) -> bool {
        matches!(
            (side, self.chunk.kind),
            (
                Side::Left,
                ChunkKind::Ours | ChunkKind::Both | ChunkKind::Conflict
            ) | (
                Side::Right,
                ChunkKind::Theirs | ChunkKind::Both | ChunkKind::Conflict
            )
        )
    }

    pub fn take(&self, side: Side) -> Take {
        match side {
            Side::Left => self.left,
            Side::Right => self.right,
        }
    }

    pub(in crate::editor::model::merge) fn set_take(&mut self, side: Side, take: Take) {
        match side {
            Side::Left => self.left = take,
            Side::Right => self.right = take,
        }
    }

    /// The block's lines on a side.
    pub fn lines(&self, side: Side) -> &Range<u32> {
        match side {
            Side::Left => &self.chunk.ours,
            Side::Right => &self.chunk.theirs,
        }
    }
}

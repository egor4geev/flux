use std::ops::Range;

use flux_git::{Chunk, ChunkKind};

use crate::model::merge::{Block, Side, Take, Tone};

impl Block {
    pub(in crate::model::merge) fn new(chunk: Chunk, result: Range<u32>) -> Self {
        // What both sides did alike is in the result from the start; everything else waits.
        let (left, right, order) = match chunk.kind {
            ChunkKind::Ours => (Take::Pending, Take::Ignored, Vec::new()),
            ChunkKind::Theirs => (Take::Ignored, Take::Pending, Vec::new()),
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
            edited: false,
        }
    }

    pub fn is_conflict(&self) -> bool {
        self.chunk.kind == ChunkKind::Conflict
    }

    /// It still needs a decision.
    pub fn pending(&self) -> bool {
        !self.edited && (self.left == Take::Pending || self.right == Take::Pending)
    }

    /// The side still can be taken or left out.
    pub fn offers(&self, side: Side) -> bool {
        self.pending() && self.take(side) == Take::Pending
    }

    pub fn tone(&self) -> Tone {
        match (self.pending(), self.is_conflict()) {
            (false, _) => Tone::Done,
            (true, true) => Tone::Conflict,
            (true, false) => Tone::Change,
        }
    }

    /// The side's lines were left out.
    pub fn left_out(&self, side: Side) -> bool {
        self.changed_on(side) && self.take(side) == Take::Ignored
    }

    /// Whether the side changed these lines.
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

    pub(in crate::model::merge) fn set_take(&mut self, side: Side, take: Take) {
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

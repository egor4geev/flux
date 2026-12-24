use flux_git::ConflictSide;

use crate::model::merge::Side;

impl Side {
    pub fn other(self) -> Side {
        match self {
            Side::Left => Side::Right,
            Side::Right => Side::Left,
        }
    }

    pub fn conflict_side(self) -> ConflictSide {
        match self {
            Side::Left => ConflictSide::Ours,
            Side::Right => ConflictSide::Theirs,
        }
    }
}

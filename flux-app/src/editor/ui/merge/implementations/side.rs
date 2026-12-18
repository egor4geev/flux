use flux_git::ConflictSide;

use crate::editor::ui::merge::Side;

impl Side {
    pub(in crate::editor::ui::merge) fn other(self) -> Side {
        match self {
            Side::Left => Side::Right,
            Side::Right => Side::Left,
        }
    }

    pub(in crate::editor::ui::merge) fn conflict_side(self) -> ConflictSide {
        match self {
            Side::Left => ConflictSide::Ours,
            Side::Right => ConflictSide::Theirs,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::ui::merge::MergeModel;

    #[test]
    fn non_conflicting_changes_are_applied_from_the_start() {
        let model = MergeModel::new(
            "1\n2\n3\n4\n5\n",
            "0\n1\n2\n3\n4\n5\n",
            "1\n2\n3\n4\nFIVE\n",
        );
        assert_eq!(model.initial, "0\n1\n2\n3\n4\nFIVE\n");
        assert_eq!(model.unresolved(), 0);
        assert_eq!(model.conflicts(), 0);
        assert!(model.blocks.iter().all(|block| !block.pending()));
        assert!(model.blocks[0].changed_on(Side::Left) && !model.blocks[0].changed_on(Side::Right));
    }
}

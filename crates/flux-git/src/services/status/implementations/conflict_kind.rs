use crate::services::status::ConflictKind;

impl ConflictKind {
    /// `UU`, `AA`, … → the kind.
    pub fn from_xy(xy: &str) -> Option<Self> {
        Some(match xy {
            "UU" => ConflictKind::BothModified,
            "AA" => ConflictKind::BothAdded,
            "AU" => ConflictKind::AddedByUs,
            "UA" => ConflictKind::AddedByThem,
            "DU" => ConflictKind::DeletedByUs,
            "UD" => ConflictKind::DeletedByThem,
            "DD" => ConflictKind::BothDeleted,
            _ => return None,
        })
    }

    /// Both sides have a text to merge: the merge tool applies. Otherwise one side is taken whole.
    pub fn mergeable(self) -> bool {
        matches!(self, ConflictKind::BothModified | ConflictKind::BothAdded)
    }

    /// Our side has the file.
    pub fn ours_exists(self) -> bool {
        !matches!(
            self,
            ConflictKind::DeletedByUs | ConflictKind::BothDeleted | ConflictKind::AddedByThem
        )
    }

    /// Their side has the file.
    pub fn theirs_exists(self) -> bool {
        !matches!(
            self,
            ConflictKind::DeletedByThem | ConflictKind::BothDeleted | ConflictKind::AddedByUs
        )
    }
}

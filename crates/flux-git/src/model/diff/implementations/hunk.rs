use crate::model::diff::{Hunk, HunkKind};

impl Hunk {
    pub fn kind(&self) -> HunkKind {
        if self.old.is_empty() {
            HunkKind::Added
        } else if self.new.is_empty() {
            HunkKind::Deleted
        } else {
            HunkKind::Modified
        }
    }
}

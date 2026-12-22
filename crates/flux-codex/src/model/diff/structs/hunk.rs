use crate::model::diff::HunkLine;

#[derive(Debug, Clone)]
pub(in crate::model::diff) struct Hunk {
    pub(in crate::model::diff) old_start: usize,
    pub(in crate::model::diff) old_count: usize,
    pub(in crate::model::diff) new_start: usize,
    pub(in crate::model::diff) new_count: usize,
    pub(in crate::model::diff) lines: Vec<HunkLine>,
}

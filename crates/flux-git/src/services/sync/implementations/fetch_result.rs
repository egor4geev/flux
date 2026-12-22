use crate::services::sync::FetchResult;

impl FetchResult {
    pub fn is_empty(&self) -> bool {
        self.updated.is_empty() && self.new_branches.is_empty() && self.pruned.is_empty()
    }
}

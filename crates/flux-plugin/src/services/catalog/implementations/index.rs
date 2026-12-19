use crate::services::catalog::{Index, IndexEntry};

impl Index {
    /// A published plugin by id.
    pub fn plugin(&self, id: &str) -> Option<&IndexEntry> {
        self.plugins.iter().find(|entry| entry.id == id)
    }
}

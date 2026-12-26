use crate::Board;
use flux_web::Document;
use std::sync::Arc;

impl Board {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn title(&self) -> &str {
        &self.title
    }
    pub fn document(&self) -> &Document {
        &self.document
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn snapshot(&self) -> Option<&Arc<[u8]>> {
        self.snapshot.as_ref()
    }
}

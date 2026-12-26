use std::sync::Arc;
use std::time::Instant;

use flux_web::Document;

use crate::Board;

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

    pub fn has_unread(&self) -> bool {
        self.unread
    }

    pub fn is_ready(&self) -> bool {
        self.ready
    }

    pub fn updated_at(&self) -> Option<Instant> {
        self.updated_at
    }

    pub fn reported_size(&self) -> Option<(u32, u32)> {
        self.reported_size
    }

    /// Only the window host can mark this revision unavailable.
    pub fn native_failed(&self) -> bool {
        self.native_failed
    }

    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }
}

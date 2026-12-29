use flux_web::Document;
use std::sync::Arc;
use std::time::Instant;

/// One named page, its current data and the last image captured for this revision.
#[derive(Debug, Clone)]
pub struct Board {
    pub(in crate::model) id: String,
    pub(in crate::model) title: String,
    pub(in crate::model) document: Document,
    pub(in crate::model) revision: u64,
    pub(in crate::model) snapshot: Option<Arc<[u8]>>,
    pub(in crate::model) unread: bool,
    pub(in crate::model) native_failed: bool,
    pub(in crate::model) ready: bool,
    pub(in crate::model) updated_at: Option<Instant>,
    pub(in crate::model) reported_size: Option<(u32, u32)>,
    pub(in crate::model) last_error: Option<String>,
}

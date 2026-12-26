use flux_web::Document;
use std::sync::Arc;

/// One named page, its current data and the last image captured for this revision.
#[derive(Debug, Clone)]
pub struct Board {
    pub(in crate::model) id: String,
    pub(in crate::model) title: String,
    pub(in crate::model) document: Document,
    pub(in crate::model) revision: u64,
    pub(in crate::model) snapshot: Option<Arc<[u8]>>,
}

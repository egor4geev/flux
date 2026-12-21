//! Entry in the "While Flux was closed" / paused-overflow digest.

/// Entry in the "While Flux was closed" / paused-overflow digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DigestItem {
    pub id: String,
    pub flow_id: String,
    pub flow_name: String,
    pub label: String,
    pub reason: String,
    pub count: u32,
    pub added_at_unix: u64,
}

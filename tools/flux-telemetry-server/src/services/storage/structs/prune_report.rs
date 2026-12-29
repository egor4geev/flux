/// Summary of rows removed during a retention TTL sweep.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PruneReport {
    pub raw_events_deleted: usize,
    pub received_batches_deleted: usize,
}

/// A store in the registry; dropped with the store's parser, it leaves.
pub(crate) struct StoreCount {
    pub(in crate::services::stores) key: u64,
}

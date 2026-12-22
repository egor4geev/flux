/// A store in the registry; dropped with the store, it leaves.
pub(crate) struct Registration {
    pub(in crate::model::memory) key: u64,
}

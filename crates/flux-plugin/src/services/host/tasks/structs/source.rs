/// An instance's place among the sources: it leaves when dropped.
pub(crate) struct Source {
    pub(in crate::services::host::tasks) token: u64,
}

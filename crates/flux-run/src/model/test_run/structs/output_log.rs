/// Text that grows at its end; its beginning goes when it is over the limit.
#[derive(Clone, Debug, Default)]
pub struct OutputLog {
    pub(in crate::model::test_run) inside_key: bool,
    pub(in crate::model::test_run) text: String,
    /// Bytes gone from the beginning.
    pub(in crate::model::test_run) dropped: usize,
    /// The same without the styles.
    pub(in crate::model::test_run) plain_dropped: usize,
}

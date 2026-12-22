/// What `sysctl` says about this Mac, read once.
pub(in crate::app::model::feedback) struct MacFacts {
    /// "macOS 26.1 (25B78)".
    pub(in crate::app::model::feedback) system: String,
    /// "Apple M3 Pro, arm64".
    pub(in crate::app::model::feedback) processor: String,
    pub(in crate::app::model::feedback) memory_gb: Option<u64>,
}

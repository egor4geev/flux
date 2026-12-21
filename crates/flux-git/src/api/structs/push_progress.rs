/// Progress of a push, parsed from git's stderr.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushProgress {
    /// "Writing objects", "Compressing objects", …
    pub phase: String,
    pub percent: Option<u8>,
}

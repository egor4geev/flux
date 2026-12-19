use crate::services::log::LogCommit;

impl LogCommit {
    /// The first 8 characters of the hash, as JetBrains shows it.
    pub fn short(&self) -> &str {
        &self.oid[..self.oid.len().min(8)]
    }
}

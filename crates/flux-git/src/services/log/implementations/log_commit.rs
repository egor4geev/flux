use crate::services::log::LogCommit;

impl LogCommit {
    /// The first 7 characters of the hash, as git itself shortens it.
    pub fn short(&self) -> &str {
        &self.oid[..self.oid.len().min(7)]
    }
}

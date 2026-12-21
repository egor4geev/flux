use std::fmt;

use crate::services::client::ApplyEdit;

impl fmt::Debug for ApplyEdit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ApplyEdit")
            .field("label", &self.params.label)
            .finish_non_exhaustive()
    }
}

impl ApplyEdit {
    /// `failure` — why it wasn't applied (shown by some servers).
    pub fn respond(&self, applied: bool, failure: Option<String>) {
        self.reply.send(applied, failure);
    }
}

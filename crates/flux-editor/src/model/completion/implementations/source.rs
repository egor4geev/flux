use crate::model::completion::{Source, is_trigger_character};

impl Source {
    /// Whether `c` is a non-word trigger character declared by this server.
    pub fn triggers(&self, c: char) -> bool {
        is_trigger_character(&self.triggers, c)
    }
}

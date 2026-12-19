use crate::services::host::tasks::{Source, sources};

impl Drop for Source {
    fn drop(&mut self) {
        sources()
            .0
            .lock()
            .unwrap()
            .retain(|source| source.token != self.token);
    }
}

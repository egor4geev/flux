use crate::model::claude_remote::{Watch, watchers};

impl Drop for Watch {
    fn drop(&mut self) {
        watchers()
            .lock()
            .unwrap()
            .retain(|watcher| watcher.token != self.token);
    }
}

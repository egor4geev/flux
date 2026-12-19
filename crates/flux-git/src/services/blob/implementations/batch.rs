use crate::services::blob::Batch;

impl Drop for Batch {
    fn drop(&mut self) {
        self.child.kill().ok();
        self.child.wait().ok();
    }
}

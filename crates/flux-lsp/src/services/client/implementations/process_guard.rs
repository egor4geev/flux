use crate::services::client::ProcessGuard;

impl Drop for ProcessGuard {
    fn drop(&mut self) {
        self.shared.kill();
    }
}

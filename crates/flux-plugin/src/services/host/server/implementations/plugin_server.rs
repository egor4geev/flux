use crate::services::host::server::Server;

impl Server {
    /// Stops the server, if it runs: true if it did.
    pub(in crate::services::host::server) fn stop(&mut self) -> bool {
        match self.running.take() {
            Some(shared) => {
                shared.shut_down();
                true
            }
            None => false,
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop();
    }
}

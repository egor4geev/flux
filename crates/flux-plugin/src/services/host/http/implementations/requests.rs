use std::sync::atomic::Ordering;

use ureq::Agent;

use crate::services::host::http::{Requests, new_agent};

impl Requests {
    pub(in crate::services::host::http) fn agent(&mut self) -> Agent {
        self.agent.get_or_insert_with(new_agent).clone()
    }
}

impl Drop for Requests {
    fn drop(&mut self) {
        for cancel in self.active.lock().unwrap().values() {
            cancel.store(true, Ordering::Relaxed);
        }
    }
}

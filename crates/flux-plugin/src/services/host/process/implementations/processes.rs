use std::thread;

use crate::services::host::process::terminate;
use crate::services::host::process::{Processes, login_env};

impl Processes {
    /// The pids of the programs running now, read whenever the memory report asks.
    pub(crate) fn pids(&self) -> crate::memory::Pids {
        let running = self.running.clone();
        Box::new(move || {
            let running = running.lock().unwrap_or_else(|e| e.into_inner());
            running
                .values()
                .filter_map(|started| u32::try_from(started.group).ok())
                .collect()
        })
    }

    /// Reads the login shell's environment in the background, so that the plugin's first program
    /// doesn't wait for it.
    pub(crate) fn prepare_environment(&self) {
        let _ = thread::Builder::new()
            .name("plugin login environment".into())
            .spawn(|| {
                login_env();
            });
    }
}

impl Drop for Processes {
    fn drop(&mut self) {
        let running = std::mem::take(&mut *self.running.lock().unwrap());
        for (_, started) in running {
            terminate(started.group, started.ended);
        }
    }
}

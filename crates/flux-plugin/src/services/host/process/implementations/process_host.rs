//! The `process` interface: running programs, their input and output.

use std::time::{Duration, Instant};

use crate::api::bindings::flux::plugin::process;
use crate::runtime::State;
use crate::services::host::process::no_program;
use crate::services::host::process::terminate;

/// `run`'s time limit when the plugin gives none.
const RUN_TIMEOUT: Duration = Duration::from_secs(60);

impl process::Host for State {
    fn run(
        &mut self,
        command: process::Command,
        stdin: Option<Vec<u8>>,
        timeout_ms: Option<u32>,
    ) -> Result<process::Output, String> {
        let started = Instant::now();
        let timeout = timeout_ms.map_or(RUN_TIMEOUT, |ms| Duration::from_millis(ms.into()));
        let result = self.host.run_program(&command, stdin, timeout);
        self.host.waited += started.elapsed();
        result
    }

    fn spawn(&mut self, command: process::Command) -> Result<u64, String> {
        let started = Instant::now();
        let result = self.host.spawn_program(&command);
        // The first program may have waited for the login shell's environment.
        self.host.waited += started.elapsed();
        result
    }

    fn write(&mut self, process: u64, bytes: Vec<u8>) -> Result<(), String> {
        let running = self.host.processes.running.lock().unwrap();
        let input = running
            .get(&process)
            .ok_or_else(|| no_program(process))?
            .input
            .as_ref()
            .ok_or("The program's input is closed")?;
        input
            .send(bytes)
            .map_err(|_| "The program doesn't read its input any more".to_string())
    }

    fn close_stdin(&mut self, process: u64) {
        if let Some(started) = self
            .host
            .processes
            .running
            .lock()
            .unwrap()
            .get_mut(&process)
        {
            started.input = None;
        }
    }

    fn kill(&mut self, process: u64) {
        let running = self.host.processes.running.lock().unwrap();
        if let Some(started) = running.get(&process) {
            terminate(started.group, started.ended.clone());
        }
    }

    /// API 0.5: the path of the plugin's own program, downloaded and checked first when it isn't
    /// in place ([`crate::helper_programs`]); the plugin waits, and the wait doesn't count toward its time
    /// limit. A download longer than [`PROGRESS_AFTER`] is shown in the window.
    fn helper(&mut self, name: String) -> Result<String, String> {
        let started = Instant::now();
        let result = self.host.helper(&name);
        self.host.waited += started.elapsed();
        result
    }
}

/// A helper's download is shown in the window once it takes longer than this.
pub(in crate::services::host::process) const PROGRESS_AFTER: Duration = Duration::from_secs(1);

//! The programs an installer runs, each until it ends or the install is canceled.

use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering;
use std::thread;
use std::time::Duration;

use flux_platform::process::{kill_process_group, spawn_process_group};

use crate::services::install::{CANCELED, Finished, Installer};

/// How often the end of a program and the cancel are looked for.
pub(in crate::services::install) const POLL: Duration = Duration::from_millis(150);

/// A small download, a listing: they take less than `POLL`.
const QUICK: Duration = Duration::from_millis(20);

impl Installer<'_> {
    pub(in crate::services::install) fn run(
        &self,
        command: &mut Command,
        what: &str,
    ) -> Result<Finished, String> {
        self.watch(command, what, || Ok(()))?.check(what)
    }

    /// Runs `command`, calling `tick` while it works; a cancel, or an `Err` of `tick`, ends it with
    /// everything it has started. Its output is collected on threads: a chatty npm would otherwise
    /// fill the pipe and stall.
    pub(in crate::services::install) fn watch(
        &self,
        command: &mut Command,
        what: &str,
        tick: impl Fn() -> Result<(), String>,
    ) -> Result<Finished, String> {
        self.check_cancel()?;
        command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child =
            spawn_process_group(command).map_err(|err| format!("Can't run {what}: {err}"))?;
        let stdout = child.stdout.take().map(collect);
        let stderr = child.stderr.take().map(collect);
        let mut wait = QUICK;
        let ended = loop {
            if self.cancel.load(Ordering::Relaxed) {
                break Err(CANCELED.to_string());
            }
            match child.try_wait() {
                Ok(Some(status)) => break Ok(status),
                Ok(None) => {}
                Err(err) => break Err(format!("{what}: {err}")),
            }
            if let Err(why) = tick() {
                break Err(why);
            }
            thread::sleep(wait);
            wait = (wait + QUICK).min(POLL);
        };
        let status = ended.inspect_err(|_| {
            let _ = kill_process_group(&mut child);
            let _ = child.wait();
        })?;
        let read = |reader: Option<thread::JoinHandle<Vec<u8>>>| {
            reader.and_then(|it| it.join().ok()).unwrap_or_default()
        };
        Ok(Finished {
            status,
            stdout: read(stdout),
            stderr: read(stderr),
        })
    }
}

fn collect(mut stream: impl Read + Send + 'static) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stream.read_to_end(&mut bytes);
        bytes
    })
}

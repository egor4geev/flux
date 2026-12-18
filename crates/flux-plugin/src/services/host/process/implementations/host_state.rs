use std::io::{Read, Write};
#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use crate::api::bindings::flux::plugin::process;
use crate::api::events::Event;
use crate::host::HostState;
use crate::log::Level;
use crate::runtime::HostCall;
use crate::services::host::process::terminate;
use crate::services::host::process::{
    Capture, DEFAULT_PATH, PROGRESS_AFTER, Started, exit_code, find_program, forward, login_env,
    seconds, shown, wait_drained,
};
use crate::services::host::window::missing;

/// The most of a program's stdout (and of its stderr) `run` keeps; the rest is read and dropped.
pub(in crate::services::host::process) const MAX_OUTPUT: usize = 64 << 20;

/// How long the end of a program waits for its output to drain: a program it left running may keep
/// the pipes open.
const DRAIN: Duration = Duration::from_secs(2);

/// How often a waiting `run` looks whether the plugin is stopping.
const POLL: Duration = Duration::from_millis(50);

/// …and its progress told at most this often.
const PROGRESS_EVERY: Duration = Duration::from_millis(100);

impl HostState {
    /// `process.helper`: the path, downloaded first when needed; the progress of a long download
    /// goes to the window ([`HostCall::HelperProgress`]).
    pub(in crate::services::host::process) fn helper(
        &mut self,
        name: &str,
    ) -> Result<String, String> {
        let entry = self.entry.clone();
        let begun = Instant::now();
        let mut told: Option<Instant> = None;
        let result = {
            let host = &*self;
            let mut progress = |done: u64, total: u64| {
                let now = Instant::now();
                if now.duration_since(begun) < PROGRESS_AFTER
                    || told.is_some_and(|told| now.duration_since(told) < PROGRESS_EVERY)
                {
                    return;
                }
                told = Some(now);
                host.call(HostCall::HelperProgress {
                    helper: name.to_string(),
                    progress: Some((done, total)),
                });
            };
            crate::helper_programs::ensure(&entry, name, &mut progress)
        };
        if told.is_some() {
            self.call(HostCall::HelperProgress {
                helper: name.to_string(),
                progress: None,
            });
        }
        let path = result
            .inspect_err(|err| self.warn(&format!("process.helper: {err}")))?
            .to_string_lossy()
            .into_owned();
        if begun.elapsed() >= PROGRESS_EVERY {
            self.log.write(
                Level::Info,
                &format!(
                    "The helper \"{name}\" is in place ({:.1} s): {path}",
                    begun.elapsed().as_secs_f64()
                ),
            );
        }
        self.helpers.insert(path.clone());
        Ok(path)
    }
}

impl HostState {
    /// The program's command, as the permissions allow: found in the login shell's `PATH`, in its
    /// folder (the project root by default), with the login shell's environment and the plugin's
    /// additions, in a process group of its own, with all three pipes.
    fn command(&self, command: &process::Command) -> Result<Command, String> {
        let permissions = &self.entry.manifest.permissions;
        // The plugin's own program (API 0.5): exactly the path `helper` gave.
        let helper = self.helpers.contains(&command.program);
        if !helper && !permissions.allows_program(&command.program) {
            let name = Path::new(&command.program)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| command.program.clone());
            return Err(missing(
                &format!("run {name}"),
                &format!("processes = [\"{name}\"]"),
            ));
        }
        let home = flux_platform::paths::home();
        let base = self
            .root
            .clone()
            .or(home)
            .unwrap_or_else(|| PathBuf::from("/"));
        let cwd = match &command.cwd {
            Some(cwd) => base.join(cwd),
            None => base,
        };
        if !cwd.is_dir() {
            return Err(format!("The folder {} isn't there", cwd.display()));
        }
        let env = login_env();
        // Windows names variables in any case ("Path").
        let path = env
            .iter()
            .find(|(name, _)| {
                name == "PATH" || (cfg!(windows) && name.eq_ignore_ascii_case("PATH"))
            })
            .map_or(DEFAULT_PATH, |(_, value)| value.as_str());
        let program = find_program(&command.program, path, &cwd)?;
        let mut process = Command::new(&program);
        process
            .args(&command.args)
            .current_dir(&cwd)
            .envs(env.iter().map(|(name, value)| (name, value)))
            .envs(command.env.iter().map(|(name, value)| (name, value)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(unix)]
        process.process_group(0);
        #[cfg(windows)]
        flux_platform::process::Background::background(&mut process);
        self.log.write(
            Level::Info,
            &format!("Runs {} in {}", shown(command), cwd.display()),
        );
        Ok(process)
    }

    /// `run`: the program to its end, its output, or why not.
    pub(in crate::services::host::process) fn run_program(
        &mut self,
        command: &process::Command,
        stdin: Option<Vec<u8>>,
        timeout: Duration,
    ) -> Result<process::Output, String> {
        let mut child = self
            .command(command)?
            .spawn()
            .map_err(|err| format!("Couldn't start {}: {err}", command.program))?;
        let group = child.id() as i32;
        let ended = Arc::new(AtomicBool::new(false));
        if let Some(mut input) = child.stdin.take() {
            // Written by a thread: a program that doesn't read its input won't block the plugin.
            let bytes = stdin.unwrap_or_default();
            thread::spawn(move || {
                let _ = input.write_all(&bytes);
            });
        }
        let stdout = Capture::start(child.stdout.take());
        let stderr = Capture::start(child.stderr.take());
        let (status_tx, status_rx) = mpsc::channel();
        let reaped = ended.clone();
        thread::spawn(move || {
            let status = child.wait();
            reaped.store(true, Ordering::SeqCst);
            let _ = status_tx.send(status);
        });
        let deadline = Instant::now() + timeout;
        let status = loop {
            match status_rx.recv_timeout(POLL) {
                Ok(status) => {
                    break status.map_err(|err| format!("{} failed: {err}", command.program))?;
                }
                Err(RecvTimeoutError::Timeout) if self.cancel.load(Ordering::Relaxed) => {
                    terminate(group, ended);
                    return Err("The plugin is stopping".into());
                }
                Err(RecvTimeoutError::Timeout) if Instant::now() >= deadline => {
                    terminate(group, ended);
                    return Err(format!(
                        "{} didn't finish in {}; it was stopped",
                        command.program,
                        seconds(timeout)
                    ));
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(format!("{} was lost", command.program));
                }
            }
        };
        let drained = Instant::now() + DRAIN;
        let stdout = stdout.finish(drained);
        let stderr = stderr.finish(drained);
        if stdout.1 || stderr.1 {
            self.warn(&format!(
                "{}: the output was longer than {} MB; the rest was dropped",
                command.program,
                MAX_OUTPUT >> 20
            ));
        }
        Ok(process::Output {
            exit_code: exit_code(&status),
            stdout: stdout.0,
            stderr: stderr.0,
        })
    }

    /// `spawn`: starts the program; its output and its end come as events.
    pub(in crate::services::host::process) fn spawn_program(
        &mut self,
        command: &process::Command,
    ) -> Result<u64, String> {
        let mut child = self
            .command(command)?
            .spawn()
            .map_err(|err| format!("Couldn't start {}: {err}", command.program))?;
        let id = self.next_id();
        let group = child.id() as i32;
        let ended = Arc::new(AtomicBool::new(false));
        let input = child.stdin.take().map(|mut pipe| {
            let (sender, bytes) = mpsc::channel::<Vec<u8>>();
            // Ends when the input is closed (the sender goes) or the program stops reading.
            thread::spawn(move || {
                for bytes in bytes {
                    if pipe.write_all(&bytes).and_then(|()| pipe.flush()).is_err() {
                        break;
                    }
                }
            });
            sender
        });
        let (drained_tx, drained) = mpsc::channel();
        let pipes: [(Option<Box<dyn Read + Send>>, process::OutputChannel); 2] = [
            (
                child
                    .stdout
                    .take()
                    .map(|pipe| Box::new(pipe) as Box<dyn Read + Send>),
                process::OutputChannel::Stdout,
            ),
            (
                child
                    .stderr
                    .take()
                    .map(|pipe| Box::new(pipe) as Box<dyn Read + Send>),
                process::OutputChannel::Stderr,
            ),
        ];
        for (pipe, channel) in pipes {
            let Some(pipe) = pipe else { continue };
            let events = self.events.clone();
            let drained_tx = drained_tx.clone();
            thread::spawn(move || {
                forward(pipe, id, channel, &events);
                let _ = drained_tx.send(());
            });
        }
        drop(drained_tx);
        // Known before the waiter can forget it: a program that ends at once is forgotten after.
        self.processes.running.lock().unwrap().insert(
            id,
            Started {
                group,
                input,
                ended: ended.clone(),
            },
        );
        let running = self.processes.running.clone();
        let events = self.events.clone();
        thread::spawn(move || {
            let status = child.wait();
            ended.store(true, Ordering::SeqCst);
            // The output first: both pipes reach their end (or a program it left behind keeps
            // them open, and the end comes anyway).
            wait_drained(&drained, Instant::now() + DRAIN);
            running.lock().unwrap().remove(&id);
            let code = status.ok().and_then(|status| exit_code(&status));
            events.send(Event::ProcessExited((id, code)));
        });
        Ok(id)
    }
}

use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};
use std::{io, thread};

use futures::channel::{mpsc as async_mpsc, oneshot};
use serde_json::Value;

use crate::cli::{Cli, LaunchOptions};
use crate::protocol::{self, HostRequest};
use crate::services::process::{
    Process, ProcessEvent, Waiters, lock, new_uuid, spawn_reader, spawn_stderr, spawn_writer,
};
use crate::types::UserInput;

/// After stdin closes, the CLI gets this long to finish before it is killed.
pub(in crate::services::process) const EXIT_GRACE: Duration = Duration::from_secs(5);

impl Process {
    /// Starts `claude` in host mode in `options.cwd`. The first request should be
    /// [`HostRequest::Initialize`]; user messages may follow at once.
    pub fn spawn(
        cli: &Cli,
        options: &LaunchOptions,
    ) -> io::Result<(Process, async_mpsc::UnboundedReceiver<ProcessEvent>)> {
        let log = std::env::var_os("FLUX_CLAUDE_LOG").is_some_and(|value| value == "1");
        let mut command = cli.command();
        command
            .args(options.args())
            .current_dir(&options.cwd)
            // `session_state_changed` (idle / running / requires_action), as the SDK asks for it.
            .env("CLAUDE_CODE_SDK_READS_SESSION_STATE", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for (key, value) in &options.extra_env {
            if value.is_empty() {
                command.env_remove(key);
            } else {
                command.env(key, value);
            }
        }
        if log {
            eprintln!(
                "[claude] spawn {} {}",
                cli.path.display(),
                options.args().join(" ")
            );
        }
        let mut child = flux_platform::process::spawn_process_group(&mut command)?;
        let pid = child.id();
        let stdin = child.stdin.take().expect("stdin is piped");
        let stdout = child.stdout.take().expect("stdout is piped");
        let stderr = child.stderr.take().expect("stderr is piped");
        let child = Arc::new(Mutex::new(child));
        let waiters: Waiters = Arc::default();
        let (events, receiver) = async_mpsc::unbounded();

        let (writer, lines) = mpsc::channel::<Vec<u8>>();
        spawn_writer(stdin, lines, log)?;
        let stderr_lines = spawn_stderr(stderr, log)?;
        spawn_reader(
            stdout,
            child.clone(),
            waiters.clone(),
            stderr_lines,
            events,
            log,
        )?;

        let process = Process {
            child,
            stdin: Mutex::new(Some(writer)),
            waiters,
            next_request: AtomicU64::new(1),
            pid,
            log,
        };
        Ok((process, receiver))
    }

    pub fn pid(&self) -> u32 {
        self.pid
    }

    /// Sends the user's message and returns its uuid (the CLI's lifecycle frames refer to it).
    pub fn send_user(&self, input: &UserInput) -> String {
        let uuid = new_uuid();
        self.send_user_with_id(&uuid, input);
        uuid
    }

    pub(crate) fn send_user_with_id(&self, uuid: &str, input: &UserInput) {
        self.write(&protocol::user_message(uuid, input));
    }

    /// A message of the host's own text ([`protocol::context_message`]: a `!` command's records);
    /// returns its uuid.
    pub fn send_context(&self, text: &str, query: bool) -> String {
        let uuid = new_uuid();
        self.write(&protocol::context_message(&uuid, text, query));
        uuid
    }

    /// A control request; the answer comes through the returned channel (canceled — the process
    /// is gone).
    pub fn request(&self, request: &HostRequest) -> oneshot::Receiver<Result<Value, String>> {
        let id = format!("flux-{}", self.next_request.fetch_add(1, Ordering::Relaxed));
        let (sender, receiver) = oneshot::channel();
        lock(&self.waiters).insert(id.clone(), sender);
        self.write(&protocol::control_request(&id, request));
        receiver
    }

    /// Answers one of the CLI's requests.
    pub fn respond(&self, id: &str, response: Value) {
        self.write(&protocol::control_success(id, response));
    }

    /// Refuses one of the CLI's requests.
    pub fn respond_error(&self, id: &str, error: &str) {
        self.write(&protocol::control_error(id, error));
    }

    /// Closes stdin: the CLI finishes and exits (killed if it doesn't within a few seconds).
    pub fn close(&self) {
        if lock(&self.stdin).take().is_none() {
            return;
        }
        let child = self.child.clone();
        thread::Builder::new()
            .name("claude-exit".into())
            .spawn(move || {
                let deadline = Instant::now() + EXIT_GRACE;
                while Instant::now() < deadline {
                    if !matches!(lock(&child).try_wait(), Ok(None)) {
                        return;
                    }
                    thread::sleep(Duration::from_millis(50));
                }
                let _ = flux_platform::process::kill_process_group(&mut lock(&child));
            })
            .ok();
    }

    /// Kills the process at once, with what it started. Its input closes after that: an agent that
    /// ends by itself at the end of the input leaves its commands without a parent, and Windows
    /// finds them only by it.
    pub fn kill(&self) {
        let _ = flux_platform::process::kill_process_group(&mut lock(&self.child));
        lock(&self.stdin).take();
    }

    fn write(&self, frame: &Value) {
        let mut line = frame.to_string();
        if self.log {
            eprintln!("[claude] > {line}");
        }
        line.push('\n');
        if let Some(stdin) = lock(&self.stdin).as_ref() {
            stdin.send(line.into_bytes()).ok();
        }
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        self.close();
    }
}

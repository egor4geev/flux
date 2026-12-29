use super::super::RunHandle;
use crate::{RunError, RunEvent, RunSpec, RunState, login_shell_command};
use flux_platform::process::{Background, kill_process_group, spawn_process_group};
use futures::channel::mpsc::{self, UnboundedReceiver, UnboundedSender};
use std::{
    io::{self, BufRead, BufReader, Read},
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{RecvTimeoutError, SyncSender, sync_channel},
    },
    thread,
    time::{Duration, Instant},
};

impl RunHandle {
    /// Start a worker that exclusively owns and reaps each child.
    pub fn spawn(spec: RunSpec) -> Result<Self, RunError> {
        let (tx, rx) = mpsc::unbounded();
        let running = Arc::new(AtomicBool::new(true));
        let stop_requested = Arc::new(AtomicBool::new(false));
        let active = running.clone();
        let stop = stop_requested.clone();
        thread::Builder::new()
            .name("flux-run".into())
            .spawn(move || {
                let (state, code) = run(&spec, &stop, &tx).unwrap_or_else(|e| {
                    (
                        RunState::Failed {
                            message: e.to_string(),
                        },
                        None,
                    )
                });
                active.store(false, Ordering::Release);
                let _ = tx.unbounded_send(RunEvent::StateChanged(state));
                let _ = tx.unbounded_send(RunEvent::Exited(code));
            })
            .map_err(|e| RunError::SpawnFailed(e.to_string()))?;
        Ok(Self {
            running,
            stop_requested,
            events: Some(rx),
        })
    }

    /// The worker observes cancellation between polls, including during pre-launch.
    pub fn stop(&self) {
        self.stop_requested.store(true, Ordering::Release)
    }
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Acquire)
    }
    pub fn take_events(&mut self) -> Option<UnboundedReceiver<RunEvent>> {
        self.events.take()
    }
}

fn run(
    spec: &RunSpec,
    stop: &AtomicBool,
    tx: &UnboundedSender<RunEvent>,
) -> io::Result<(RunState, Option<i32>)> {
    if let Some((program, args)) = &spec.pre_launch {
        let _ = tx.unbounded_send(RunEvent::StateChanged(RunState::Building));
        let code = launch(spec, program, args, stop, tx)?;
        if stop.load(Ordering::Acquire) {
            return Ok((RunState::Exited { code: None }, None));
        }
        if code != Some(0) {
            let message = code.map_or_else(
                || "Pre-launch terminated".into(),
                |n| format!("Pre-launch exited with code {n}"),
            );
            return Ok((RunState::Failed { message }, code));
        }
    }
    if stop.load(Ordering::Acquire) {
        return Ok((RunState::Exited { code: None }, None));
    }
    let _ = tx.unbounded_send(RunEvent::StateChanged(RunState::Running));
    let code = launch(spec, &spec.program, &spec.args, stop, tx)?;
    Ok((RunState::Exited { code }, code))
}

fn launch(
    spec: &RunSpec,
    program: &str,
    args: &[String],
    stop: &AtomicBool,
    tx: &UnboundedSender<RunEvent>,
) -> io::Result<Option<i32>> {
    let (exe, argv) = login_shell_command(program, args);
    let mut command = Command::new(exe);
    command
        .background()
        .args(argv)
        .current_dir(&spec.cwd)
        .envs(spec.env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if stop.load(Ordering::Acquire) {
        return Ok(None);
    }
    let mut child = spawn_process_group(&mut command)?;
    let result = monitor(&mut child, stop, tx);
    if result.is_err() {
        let _ = kill_process_group(&mut child);
        let _ = child.wait();
    }
    result
}

fn monitor(
    child: &mut Child,
    stop: &AtomicBool,
    tx: &UnboundedSender<RunEvent>,
) -> io::Result<Option<i32>> {
    let (lines, rx) = sync_channel(256);
    if let Some(stdout) = child.stdout.take() {
        reader(stdout, lines.clone())?
    }
    if let Some(stderr) = child.stderr.take() {
        reader(stderr, lines.clone())?
    }
    drop(lines);
    let tick = Duration::from_millis(20);
    let mut killed = false;
    let status = loop {
        if !killed && stop.load(Ordering::Acquire) {
            let _ = kill_process_group(child);
            killed = true;
        }
        if let Some(status) = child.try_wait()? {
            break status;
        }
        match rx.recv_timeout(tick) {
            Ok(line) => {
                let _ = tx.unbounded_send(RunEvent::OutputLine(line));
            }
            Err(RecvTimeoutError::Disconnected) => thread::sleep(tick),
            Err(RecvTimeoutError::Timeout) => {}
        }
    };
    // A daemon may have inherited the pipes. Bound the final drain and keep
    // the event sender on this thread so no output can follow Exited.
    let deadline = Instant::now() + Duration::from_secs(1);
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        let Ok(line) = rx.recv_timeout(left) else {
            break;
        };
        let _ = tx.unbounded_send(RunEvent::OutputLine(line));
    }
    Ok(status.code())
}

fn reader(pipe: impl Read + Send + 'static, tx: SyncSender<String>) -> io::Result<()> {
    thread::Builder::new().spawn(move || {
        let mut input = BufReader::new(pipe);
        let mut buf = Vec::new();
        loop {
            buf.clear();
            // Split pathological newline-free output into bounded chunks.
            match input.by_ref().take(1024 * 1024).read_until(b'\n', &mut buf) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    let line = String::from_utf8_lossy(&buf)
                        .trim_end_matches(['\r', '\n'])
                        .to_owned();
                    if tx.send(line).is_err() {
                        break;
                    }
                }
            }
        }
    })?;
    Ok(())
}

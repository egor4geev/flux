use super::super::{Batch, Control, Preparing};
use crate::api::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::{
    sync::{Arc, mpsc},
    thread,
    time::Duration,
};

impl Preparing {
    pub(in crate::services::session) fn prepare(
        launch: impl FnOnce(&Self) -> Result<DebugLaunch, DebugError>,
        control: Arc<Control>,
        batch: &mut Batch,
    ) -> Result<DebugLaunch, DebugError> {
        // Installers can report progress from several threads. Only this scoped worker
        // touches the batch, including during long silent stretches of a build.
        thread::scope(|scope| {
            let (events, rx) = mpsc::sync_channel(16);
            thread::Builder::new()
                .name("dap-progress".into())
                .spawn_scoped(scope, move || {
                    loop {
                        match rx.recv_timeout(Duration::from_millis(50)) {
                            Ok(event) => batch.push(event),
                            Err(mpsc::RecvTimeoutError::Timeout) => {}
                            Err(mpsc::RecvTimeoutError::Disconnected) => break,
                        }
                        batch.flush();
                    }
                })
                .map_err(|e| DebugError::Spawn(e.to_string()))?;
            let prep = Self { control, events };
            let result = launch(&prep);
            if prep.canceled() {
                return Err(DebugError::Canceled);
            }
            if result.is_ok() {
                prep.step(StartStep::Connecting)
            }
            result
        })
    }

    /// Runs one preparation command in an owned process group. The caller receives
    /// individual lines on this thread, without their line endings.
    pub fn run(
        &self,
        command: std::process::Command,
        mut line: impl FnMut(OutputKind, &str),
    ) -> Result<std::process::ExitStatus, DebugError> {
        self.run_raw(command, |kind, bytes| {
            let text = String::from_utf8_lossy(bytes);
            line(kind, text.trim_end_matches(['\r', '\n']));
        })
    }

    /// [`Self::run`] for a command that prints something else than UTF-8: the bytes come in pieces
    /// that end anywhere.
    pub fn run_raw(
        &self,
        mut command: std::process::Command,
        mut piece: impl FnMut(OutputKind, &[u8]),
    ) -> Result<std::process::ExitStatus, DebugError> {
        use super::super::Adapter;
        use flux_platform::process::Background;
        use std::io::ErrorKind;
        use std::{process::Stdio, time::Instant};
        command
            .background()
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut program = Adapter::track(&mut command, &self.control).map_err(|e| {
            if self.canceled() {
                DebugError::Canceled
            } else if let Some(dir) = command.get_current_dir().filter(|dir| !dir.is_dir()) {
                DebugError::Spawn(dir.to_string_lossy().into_owned())
            } else if e.kind() == ErrorKind::NotFound {
                DebugError::MissingProgram(command.get_program().to_string_lossy().into())
            } else {
                DebugError::Spawn(e.to_string())
            }
        })?;
        drop(command);
        let (tx, rx) = mpsc::sync_channel(128);
        if let Some(stdout) = program.child.stdout.take() {
            pieces(stdout, OutputKind::Stdout, tx.clone())?
        }
        if let Some(stderr) = program.child.stderr.take() {
            pieces(stderr, OutputKind::Stderr, tx.clone())?
        }
        drop(tx);
        let mut ended = None;
        let mut snapshot = Instant::now();
        loop {
            if self.canceled() {
                return Err(DebugError::Canceled);
            }
            if ended.is_none()
                && let Some(status) = program
                    .child
                    .try_wait()
                    .map_err(|e| DebugError::Spawn(e.to_string()))?
            {
                ended = Some((status, Instant::now()))
            }
            if snapshot.elapsed() >= Duration::from_secs(1) {
                program.remember();
                snapshot = Instant::now()
            }
            let disconnected = match rx.recv_timeout(Duration::from_millis(20)) {
                Ok((kind, bytes)) => {
                    piece(kind, &bytes);
                    continue;
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => true,
                Err(mpsc::RecvTimeoutError::Timeout) => false,
            };
            if let Some((status, at)) = ended
                && (disconnected || at.elapsed() > Duration::from_millis(300))
                && !self.canceled()
            {
                // A completed build may have started a persistent compiler daemon.
                program.released = true;
                return Ok(status);
            }
            if disconnected {
                thread::sleep(Duration::from_millis(20));
            }
        }
    }

    /// Announces a change in preparation progress.
    pub fn step(&self, step: StartStep) {
        let _ = self
            .events
            .send(DebugEvent::Status(DebugStatus::Starting(step)));
    }
    /// Appends build output, subject to the same budget as program output.
    pub fn output(&self, text: &str) {
        self.print(OutputKind::Build, text);
    }
    /// A line of Flux's own that the user has to see.
    pub fn warn(&self, text: &str) {
        self.print(OutputKind::Important, text);
    }
    fn print(&self, kind: OutputKind, text: &str) {
        let _ = self.events.send(DebugEvent::Output(DebugOutput {
            kind,
            text: text.into(),
            place: None,
            children: None,
        }));
    }
    /// Whether the caller has stopped the session.
    pub fn canceled(&self) -> bool {
        self.cancel_flag().load(Ordering::Acquire)
    }
    /// Shared cancellation flag for installers and build loops.
    pub fn cancel_flag(&self) -> &AtomicBool {
        &self.control.cancel
    }
}

/// Sends what comes from `pipe` a line at a time, a very long one in parts.
fn pieces(
    pipe: impl std::io::Read + Send + 'static,
    kind: OutputKind,
    tx: mpsc::SyncSender<(OutputKind, Vec<u8>)>,
) -> Result<(), DebugError> {
    use std::io::{BufRead, BufReader, Read};
    thread::Builder::new()
        .name("dap-build-output".into())
        .spawn(move || {
            let mut source = BufReader::new(pipe);
            loop {
                let mut bytes = vec![];
                let line = source.by_ref().take(1024 * 1024);
                match { line }.read_until(b'\n', &mut bytes) {
                    Ok(0) | Err(_) => return,
                    Ok(_) if tx.send((kind, bytes)).is_err() => return,
                    Ok(_) => {}
                }
            }
        })
        .map_err(|e| DebugError::Spawn(e.to_string()))?;
    Ok(())
}

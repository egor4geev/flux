use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{RecvTimeoutError, SyncSender, sync_channel};
use std::thread;
use std::time::{Duration, Instant};

use flux_platform::path_style::file_url;
use flux_platform::process::{
    Background, interrupt_process_group, kill_group_of, kill_process_group, spawn_process_group,
};
use futures::SinkExt;
use futures::channel::mpsc::{self, Receiver, Sender};
use futures::executor::block_on;

use crate::api::{RunError, RunSpec, RunState, TestEvent, TestLaunch, TestRunner};
use crate::model::command::login_shell_command;
use crate::model::parsing::{RunParser, parser};
use crate::services::test_process::{Program, TestProcess};

/// Events go out together at most this often: a frame of the list, not a line of the output.
const BATCH: Duration = Duration::from_millis(50);

/// This many batches wait for the window; then the tests that print faster than it draws wait too.
const WAITING: usize = 32;

/// How often the end of the process and Stop are looked for.
const TICK: Duration = Duration::from_millis(20);

/// Asked to stop, the tests have this long to end by themselves.
const GRACE: Duration = Duration::from_secs(2);

/// A line longer than this is read in parts.
const MAX_LINE: u64 = 1024 * 1024;

/// A report longer than this isn't read.
const MAX_REPORT: u64 = 64 * 1024 * 1024;

impl TestProcess {
    /// Starts the tests. The events come in batches; the last of them is the state the run ended
    /// in ([`TestEvent::State`]).
    pub fn spawn(launch: TestLaunch) -> Result<(Self, Receiver<Vec<TestEvent>>), RunError> {
        let (mut sender, events) = mpsc::channel(WAITING);
        let stop = Arc::new(AtomicBool::new(false));
        let pid = Arc::new(AtomicU32::new(0));
        let (asked, running) = (stop.clone(), pid.clone());
        thread::Builder::new()
            .name("flux-tests".into())
            .spawn(move || {
                let state = run(&launch, &asked, &running, &mut sender).unwrap_or_else(|error| {
                    let error = RunError::SpawnFailed(error.to_string());
                    RunState::Failed { error }
                });
                send(&mut sender, vec![TestEvent::State(state)]);
            })
            .map_err(|error| RunError::SpawnFailed(error.to_string()))?;
        Ok((Self { stop, pid }, events))
    }

    /// Asks the tests to end; those that don't are ended a little later.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Release);
    }

    /// Ends the tests and what they started at once, whatever has become of `self` by then: when
    /// Flux quits, nobody is left to do it a little later.
    pub fn killer(&self) -> impl FnOnce() + Send + 'static + use<> {
        let (stop, pid) = (self.stop.clone(), self.pid.clone());
        move || {
            stop.store(true, Ordering::Release);
            match pid.load(Ordering::Acquire) {
                0 => {}
                pid => kill_group_of(pid),
            }
        }
    }
}

impl Drop for TestProcess {
    fn drop(&mut self) {
        self.stop();
    }
}

/// The events go to the window; without a listener the tests are being stopped anyway.
fn send(events: &mut Sender<Vec<TestEvent>>, batch: Vec<TestEvent>) {
    let _ = block_on(events.send(batch));
}

fn run(
    launch: &TestLaunch,
    stop: &Arc<AtomicBool>,
    pid: &Arc<AtomicU32>,
    events: &mut Sender<Vec<TestEvent>>,
) -> io::Result<RunState> {
    if let Some((program, args)) = &launch.spec.pre_launch {
        send(events, vec![TestEvent::State(RunState::Building)]);
        let mut output = parser(launch);
        output.cancel_on(stop);
        let mut child = Program::start(&launch.spec, program, args, pid)?;
        let code = child.follow(stop, events, |line, _, out| {
            out.push(TestEvent::Output(output.output(&format!("{line}\n"))))
        })?;
        if code != Some(0) {
            return Ok(RunState::Exited { code });
        }
    }
    if stop.load(Ordering::Acquire) {
        return Ok(RunState::Exited { code: None });
    }
    send(events, vec![TestEvent::State(RunState::Running)]);
    let mut result = Some(0);
    for part in launch
        .parts()
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?
    {
        if stop.load(Ordering::Acquire) {
            return Ok(RunState::Exited { code: None });
        }
        let code = execute(part, stop, pid, events)?;
        if code != Some(0) {
            result = code
        }
        if code.is_none() {
            break;
        }
    }
    Ok(RunState::Exited { code: result })
}

/// Allocate files per process. A cloned launch can run twice, even concurrently.
fn execute(
    mut launch: TestLaunch,
    stop: &Arc<AtomicBool>,
    pid: &Arc<AtomicU32>,
    events: &mut Sender<Vec<TestEvent>>,
) -> io::Result<Option<i32>> {
    let mut parser = parser(&launch);
    parser.cancel_on(stop);
    let mut spec = launch.spec;
    let mut temporary = None;
    if let Some(path) = launch.report.as_ref() {
        let file = tempfile::Builder::new()
            .prefix("flux-report-")
            .rand_bytes(24)
            .tempfile()?;
        for arg in &mut spec.args {
            if let Some((key, value)) = arg.split_once('=')
                && Path::new(value) == path
            {
                *arg = format!("{key}={}", file.path().display());
            }
        }
        launch.report = Some(file.path().to_owned());
        temporary = Some(file);
    } else if launch.runner == TestRunner::Node {
        let mut file = tempfile::Builder::new()
            .prefix("flux-")
            .suffix(".cjs")
            .rand_bytes(24)
            .tempfile()?;
        file.write_all(include_bytes!("node.cjs"))?;
        for arg in &mut spec.args {
            if arg == "--test-reporter=flux-reporter.cjs" {
                // Node loads it as a module: in a bare path `C:` would be the scheme of a URL.
                *arg = format!("--test-reporter={}", file_url(file.path()));
            }
        }
        temporary = Some(file);
    }
    let color = if launch.runner == TestRunner::Cargo {
        "CARGO_TERM_COLOR"
    } else {
        "FORCE_COLOR"
    };
    if !spec
        .env
        .iter()
        .any(|(key, _)| key == color || key == "NO_COLOR")
    {
        spec.env.push((
            color.into(),
            if launch.runner == TestRunner::Cargo {
                "always"
            } else {
                "1"
            }
            .into(),
        ));
    }
    let mut child = Program::start(&spec, &spec.program, &spec.args, pid)?;
    let code = child.follow(stop, events, |line, now, out| parser.line(line, now, out))?;
    let mut last = Vec::new();
    let report = launch.report.as_deref().and_then(read_report);
    parser.end(report.as_deref(), &mut last);
    drop(temporary);
    if !last.is_empty() {
        send(events, last)
    }
    Ok(code)
}

fn read_report(path: &Path) -> Option<String> {
    let mut text = Vec::new();
    let meta = path.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_REPORT {
        return None;
    }
    let file = std::fs::File::open(path).ok()?;
    file.take(MAX_REPORT).read_to_end(&mut text).ok()?;
    Some(String::from_utf8_lossy(&text).into_owned())
}

impl Program {
    fn start(
        spec: &RunSpec,
        program: &str,
        args: &[String],
        pid: &Arc<AtomicU32>,
    ) -> io::Result<Self> {
        let (exe, args) = login_shell_command(program, args);
        let (output, input) = io::pipe()?;
        let mut command = Command::new(exe);
        command
            .background()
            .args(args)
            .current_dir(&spec.cwd)
            .envs(spec.env.iter().map(|(name, value)| (name, value)))
            .stdin(Stdio::null())
            .stdout(input.try_clone()?)
            .stderr(input);
        let child = spawn_process_group(&mut command)?;
        pid.store(child.id(), Ordering::Release);
        // The command holds its ends of the pipe: with them the output would never end.
        drop(command);
        let (sender, lines) = sync_channel(1024);
        thread::Builder::new()
            .name("flux-tests-output".into())
            .spawn(move || read_lines(output, &sender))?;
        Ok(Self {
            child,
            lines,
            pid: pid.clone(),
        })
    }

    /// Reads the output to its end through `read` and says how the program ended.
    fn follow(
        &mut self,
        stop: &AtomicBool,
        events: &mut Sender<Vec<TestEvent>>,
        mut read: impl FnMut(&str, Instant, &mut Vec<TestEvent>),
    ) -> io::Result<Option<i32>> {
        let mut batch = Vec::new();
        let mut sent = Instant::now();
        let mut asked: Option<Instant> = None;
        let mut ended = None;
        loop {
            let now = Instant::now();
            if stop.load(Ordering::Acquire) {
                match asked {
                    None => {
                        interrupt_process_group(&mut self.child)?;
                        asked = Some(now);
                    }
                    Some(at) if now.duration_since(at) > GRACE => {
                        let _ = kill_process_group(&mut self.child);
                    }
                    Some(_) => {}
                }
            }
            if ended.is_none()
                && let Some(status) = self.child.try_wait()?
            {
                // What it started may hold the output for ever: its last words, and enough.
                ended = Some((status, now));
            }
            match self.lines.recv_timeout(TICK) {
                Ok(line) if asked.is_none() => read(&line, Instant::now(), &mut batch),
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) if ended.is_none() => thread::sleep(TICK),
                Err(RecvTimeoutError::Disconnected) => break,
            }
            if !batch.is_empty() && sent.elapsed() > BATCH {
                send(events, std::mem::take(&mut batch));
                sent = Instant::now();
            }
            if ended.is_some_and(|(_, at)| at.elapsed() > GRACE) {
                break;
            }
        }
        if !batch.is_empty() {
            send(events, batch);
        }
        let code = ended.and_then(|(status, _)| status.code());
        Ok(code.filter(|_| asked.is_none()))
    }
}

impl Drop for Program {
    /// Whatever is left of it goes.
    fn drop(&mut self) {
        let _ = kill_process_group(&mut self.child);
        // After the wait its id may be another program's.
        self.pid.store(0, Ordering::Release);
        let _ = self.child.wait();
    }
}

fn read_lines(output: impl Read, lines: &SyncSender<String>) {
    let mut output = BufReader::new(output);
    let mut line = Vec::new();
    loop {
        line.clear();
        match output.by_ref().take(MAX_LINE).read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                let text = String::from_utf8_lossy(&line);
                let text = text.trim_end_matches(['\r', '\n']).to_string();
                if lines.send(text).is_err() {
                    break;
                }
            }
        }
    }
}

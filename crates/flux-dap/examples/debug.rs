//! A run configuration debugged from a terminal, for checks on real adapters: it installs the
//! adapter, stops at a breakpoint, shows a variable, makes a step, goes on to the end and looks for
//! processes that are left.
//!
//! ```text
//! debug <folder for adapters> <project> <command> [key=value …]
//! ```
//!
//! `bp=src/main.rs@let total` — a breakpoint at the line with this text; `var=total`; `cwd=`, `pre=`
//! (before the command), `env=NAME=value`, `adapter=`, `browser=true`, `language=`,
//! `attach={…}` — what to join;
//! `test=tests/a.py|TestA|test_b` — only this test; `stop=Building` — Stop at this step instead;
//! `open=http://…` — a page to ask for when the program runs; `stops=3` — so many stops before going
//! on to the end; `server` — it doesn't end by itself; `quiet`.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode};
use std::thread;
use std::time::{Duration, Instant};

use flux_dap::{
    AdapterRegistry, Breakpoint, BreakpointId, DebugCommand, DebugEvent, DebugRequest,
    DebugSession, DebugState, DebugStatus, EvaluateContext, Place, Step, prepare,
};
use flux_platform::process;
use flux_run::{RunConfig, RunDebug, TestId};
use futures::channel::mpsc::{Receiver, TryRecvError};

struct Drive {
    session: DebugSession,
    events: Receiver<Vec<DebugEvent>>,
    state: DebugState,
    start: Instant,
    quiet: bool,
    /// The last answer to an evaluation.
    answer: Option<String>,
    /// Every process there has been under this one.
    processes: Vec<(u32, Option<u64>)>,
    looked: Instant,
    /// The one who asks a server for its page.
    visitor: Option<Child>,
}

impl Drive {
    fn say(&self, text: &str) {
        println!("{:>7} {text}", self.start.elapsed().as_millis());
    }

    /// Lives until `ready` or for `seconds`.
    fn until(&mut self, seconds: u64, ready: impl Fn(&Self) -> bool) -> bool {
        let end = Instant::now() + Duration::from_secs(seconds);
        while !ready(self) {
            if Instant::now() > end || self.over() {
                return false;
            }
            if self.looked.elapsed() > Duration::from_millis(200) {
                self.look();
            }
            match self.events.try_recv() {
                Ok(batch) => {
                    batch.iter().for_each(|event| self.hear(event));
                    for command in self.state.apply(batch) {
                        self.session.send(command);
                    }
                }
                Err(TryRecvError::Closed) => return false,
                Err(TryRecvError::Empty) => thread::sleep(Duration::from_millis(5)),
            }
        }
        true
    }

    fn look(&mut self) {
        self.looked = Instant::now();
        let own = process::descendants(&process::list(), std::process::id(), process::started);
        for id in own {
            let entry = (id, process::started(id));
            if !self.processes.contains(&entry) {
                self.processes.push(entry);
            }
        }
    }

    fn hear(&mut self, event: &DebugEvent) {
        match event {
            DebugEvent::Evaluated { result, .. } => {
                self.answer = Some(match result {
                    Ok(value) => value.value.clone(),
                    Err(error) => format!("refused: {error}"),
                });
            }
            DebugEvent::Output(output) if !self.quiet => {
                self.say(&format!("{:?}: {}", output.kind, output.text.trim_end()));
            }
            DebugEvent::Status(status) => self.say(&format!("{status:?}")),
            DebugEvent::Breakpoint { id, answer } if !self.quiet => {
                self.say(&format!("breakpoint {}: {answer:?}", id.0));
            }
            _ => {}
        }
    }

    fn over(&self) -> bool {
        let status = self.state.status();
        matches!(status, DebugStatus::Ended { .. } | DebugStatus::Failed(_))
    }

    fn place(&self) -> Option<Place> {
        self.state.execution().map(|(place, _)| place.clone())
    }

    fn stands(&self) -> bool {
        *self.state.status() == DebugStatus::Paused && self.place().is_some()
    }

    fn stop_place(&self) -> String {
        let threads = self.state.threads().iter();
        let process = threads
            .filter(|thread| Some(thread.id) == self.state.selected_thread())
            .find_map(|thread| thread.process.clone());
        match self.place() {
            Some(Place { path, line, column }) => {
                let (path, line, column) = (path.display(), line + 1, column + 1);
                format!("{path}:{line}:{column} in {process:?}")
            }
            None => "nowhere".into(),
        }
    }

    fn value(&mut self, name: &str, context: EvaluateContext) -> Option<String> {
        self.answer = None;
        self.session.send(DebugCommand::Evaluate {
            request: u64::MAX,
            expression: name.into(),
            frame: self.state.selected_frame().map(|frame| frame.id),
            context,
        });
        self.until(20, |drive| drive.answer.is_some());
        self.answer.clone()
    }

    fn go_on(&mut self, how: Option<Step>) {
        let Some(thread) = self.state.selected_thread() else {
            return;
        };
        self.session.send(match how {
            Some(step) => DebugCommand::Step(thread, step),
            None => DebugCommand::Continue(thread),
        });
        self.until(2, |drive| !drive.stands());
    }
}

struct Asked {
    request: DebugRequest,
    points: Vec<Breakpoint>,
    keys: Vec<(String, String)>,
}

impl Asked {
    fn read(args: &[String]) -> Option<Self> {
        let (root, command) = (PathBuf::from(args.first()?), args.get(1)?);
        let pairs = args[2..]
            .iter()
            .map(|arg| arg.split_once('=').unwrap_or((arg, "")));
        let keys: Vec<(String, String)> = pairs
            .map(|(key, value)| (key.into(), value.into()))
            .collect();
        let mut config = RunConfig::new_project("proj-1", "Live");
        config.command.clone_from(command);
        let mut debug = RunDebug::default();
        let (mut points, mut tests) = (Vec::new(), Vec::new());
        for (key, value) in &keys {
            match key.as_str() {
                "cwd" => config.cwd = Some(value.clone()),
                "pre" => config.pre_launch = Some(value.clone()),
                "env" => {
                    let (name, value) = value.split_once('=')?;
                    config.env.push((name.into(), value.into()));
                }
                "language" => {
                    config.language = serde_json::from_value(value.as_str().into()).ok()?
                }
                "adapter" => debug.adapter = Some(value.clone()),
                "attach" => {
                    debug.attach = true;
                    debug.arguments = serde_json::from_str(value).ok();
                }
                "browser" => debug.browser = value.parse().ok(),
                "test" => {
                    let mut words = value.split('|');
                    tests.push(TestId::new(words.next()?, words));
                }
                "bp" => points.push(point(&root, value, points.len() as u64)?),
                _ => {}
            }
        }
        config.debug = Some(debug);
        let request = DebugRequest {
            root,
            config,
            tests,
        };
        Some(Self {
            request,
            points,
            keys,
        })
    }

    fn key(&self, name: &str) -> Option<&str> {
        let mut keys = self.keys.iter();
        keys.find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

fn point(root: &Path, text: &str, id: u64) -> Option<Breakpoint> {
    let (file, text) = text.split_once('@')?;
    let path = root.join(file);
    let code = std::fs::read_to_string(&path).ok()?;
    Some(Breakpoint {
        id: BreakpointId(id + 1),
        line: code.lines().position(|line| line.contains(text))?,
        path,
        enabled: true,
        details: Default::default(),
    })
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let asked = args
        .first()
        .zip(Asked::read(args.get(1..).unwrap_or_default()));
    let Some((folder, asked)) = asked else {
        eprintln!("debug <folder for adapters> <project> <command> [key=value …]");
        return ExitCode::FAILURE;
    };
    flux_lsp::install::set_dir(folder.into());
    let adapters = match AdapterRegistry::default().with_project(&asked.request.root) {
        Ok(adapters) => adapters,
        Err(error) => {
            eprintln!("{error:?}");
            return ExitCode::FAILURE;
        }
    };
    let (request, points) = (asked.request.clone(), asked.points.clone());
    let started = DebugSession::start(
        move |preparing| prepare(preparing, &adapters, &request, &points),
        asked.points.clone(),
    );
    let Ok((session, events)) = started else {
        eprintln!("no thread for a session");
        return ExitCode::FAILURE;
    };
    let mut drive = Drive {
        session,
        events,
        state: DebugState::default(),
        start: Instant::now(),
        quiet: asked.key("quiet").is_some(),
        answer: None,
        processes: Vec::new(),
        looked: Instant::now(),
        visitor: None,
    };
    match checked(&mut drive, &asked) {
        true => ExitCode::SUCCESS,
        false => ExitCode::FAILURE,
    }
}

/// The whole way; whether everything went as it should.
fn checked(drive: &mut Drive, asked: &Asked) -> bool {
    if let Some(step) = asked.key("stop") {
        drive.until(300, |drive| {
            format!("{:?}", drive.state.status()).contains(step)
        });
        return ended(drive, true);
    }
    if let Some(url) = asked.key("open") {
        drive.until(300, |drive| *drive.state.status() == DebugStatus::Running);
        // Until the server listens; the answer waits for the breakpoint.
        let keys = [
            "-s",
            "-o",
            "/dev/null",
            "--retry",
            "20",
            "--retry-all-errors",
        ];
        let asked = Command::new("curl")
            .args(keys)
            .args(["--retry-delay", "1", url])
            .spawn();
        drive.visitor = asked.ok();
    }
    let stops = asked
        .key("stops")
        .and_then(|it| it.parse().ok())
        .unwrap_or(1);
    let mut stopped = true;
    for number in 1..=stops {
        stopped = drive.until(300, Drive::stands);
        if !stopped {
            println!("NO STOP");
            break;
        }
        drive.say(&format!("stop {number}: {}", drive.stop_place()));
        if let Some(name) = asked.key("var") {
            for context in [EvaluateContext::Watch, EvaluateContext::Console] {
                let value = drive.value(name, context).unwrap_or_default();
                drive.say(&format!("{name} = {value}"));
                stopped &= !value.starts_with("refused");
            }
        }
        if number < stops {
            drive.go_on(None);
        }
    }
    if stopped {
        let before = drive.place();
        drive.go_on(Some(Step::Over));
        drive.until(20, Drive::stands);
        drive.say(&format!("a step: {}", drive.stop_place()));
        stopped = drive.place() != before;
        drive.session.send(DebugCommand::Breakpoints(Vec::new()));
        drive.go_on(None);
    }
    let server = asked.key("server").is_some();
    let end = Instant::now() + Duration::from_secs(if server { 3 } else { 15 });
    // A step a breakpoint has cut short is still to end: LLDB stops there, too.
    while !drive.over() && Instant::now() < end {
        if drive.until(1, Drive::stands) {
            drive.say(&format!("stands again: {}", drive.stop_place()));
            drive.go_on(None);
        }
    }
    let own = drive.over();
    ended(drive, !own) && stopped && own != server
}

/// `stop` — it doesn't end by itself.
fn ended(drive: &mut Drive, stop: bool) -> bool {
    drive.look();
    let asked = Instant::now();
    if stop {
        drive.session.send(DebugCommand::Stop);
        drive.until(20, |drive| drive.over());
        let took = asked.elapsed().as_millis();
        drive.say(&format!("Stop took {took} ms"));
    }
    drive.until(1, |_| false);
    if let Some(mut visitor) = drive.visitor.take() {
        let _ = visitor.kill();
        let _ = visitor.wait();
    }
    thread::sleep(Duration::from_millis(500));
    let alive =
        |(id, start): &&(u32, Option<u64>)| process::alive(*id) && process::started(*id) == *start;
    let left: Vec<_> = drive
        .processes
        .iter()
        .filter(alive)
        .map(|(id, _)| id)
        .collect();
    let count = drive.processes.len();
    drive.say(&format!(
        "{:?}; {count} processes, left: {left:?}",
        drive.state.status()
    ));
    left.is_empty() && drive.over()
}

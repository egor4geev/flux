use super::super::{Adapter, Control};
use crate::{
    api::*,
    services::wire::{Link, Packet},
};
use flux_platform::process::{self, Background};
use serde_json::json;
use std::{
    io::{self, Read},
    net::{SocketAddr, TcpStream},
    process::{Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering, fence},
        mpsc::SyncSender,
    },
    thread,
    time::{Duration, Instant},
};

/// How long an adapter may take to listen. It takes a second, but not the first time: an antivirus
/// reads a debugger that was just unpacked before it lets it run (js-debug took up to 12 s so on
/// Windows for ARM).
const LISTENING: Duration = Duration::from_secs(30);

impl Adapter {
    pub(in crate::services::session) fn connect(
        id: u64,
        launch: &DebugLaunch,
        control: &Arc<Control>,
        inbox: SyncSender<Packet>,
        connect: Option<SocketAddr>,
    ) -> Result<(Option<Self>, Link), DebugError> {
        let transport = connect.map_or(launch.transport, |addr| Transport::Tcp {
            port: addr.port(),
        });
        let mut adapter = if id == 0 || transport == Transport::Stdio {
            Some(Self::spawn(id, launch, control, &inbox).map_err(spawn_error)?)
        } else {
            None
        };
        let link = match transport {
            Transport::Stdio => {
                let Some(program) = adapter.as_mut() else {
                    return Err(DebugError::Spawn("Missing adapter".into()));
                };
                let (Some(stdout), Some(stdin)) =
                    (program.child.stdout.take(), program.child.stdin.take())
                else {
                    return Err(DebugError::Spawn("Missing pipes".into()));
                };
                Link::open(id, stdout, stdin, None, inbox)
            }
            Transport::Tcp { port } => {
                let address = connect.unwrap_or_else(|| SocketAddr::from(([127, 0, 0, 1], port)));
                let start = Instant::now();
                let socket = loop {
                    if control.cancel.load(Ordering::Acquire) {
                        return Err(DebugError::Canceled);
                    }
                    if let Some(program) = adapter.as_mut()
                        && program.dead()
                    {
                        return Err(program.lost());
                    }
                    if let Ok(socket) =
                        TcpStream::connect_timeout(&address, Duration::from_millis(20))
                    {
                        break socket;
                    }
                    if id != 0 {
                        return Err(DebugError::Silent("connect".into()));
                    }
                    if start.elapsed() > LISTENING {
                        return Err(DebugError::Silent("connect".into()));
                    }
                    thread::sleep(Duration::from_millis(20));
                };
                let _ = socket.set_nodelay(true);
                Link::open(
                    id,
                    socket.try_clone().map_err(spawn_error)?,
                    socket.try_clone().map_err(spawn_error)?,
                    Some(socket),
                    inbox,
                )
            }
        }
        .map_err(spawn_error)?;
        if launch.shares_output
            && let Some(adapter) = &adapter
        {
            // Not before: nobody takes the program's words out of the inbox yet.
            adapter.lent.store(true, Ordering::Release);
        }
        Ok((adapter, link))
    }
    fn spawn(
        id: u64,
        launch: &DebugLaunch,
        control: &Arc<Control>,
        inbox: &SyncSender<Packet>,
    ) -> io::Result<Self> {
        // The program may be given the adapter's own input. An open pipe there would make it wait for
        // words that never come.
        let input = match launch.transport {
            Transport::Stdio => Stdio::piped(),
            Transport::Tcp { .. } => Stdio::null(),
        };
        let mut cmd = Command::new(&launch.program);
        cmd.background()
            .args(&launch.args)
            .current_dir(&launch.cwd)
            .envs(launch.env.iter().cloned())
            .stdin(input)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut adapter = Self::track(&mut cmd, control)?;
        let lent = adapter.lent.clone();
        let program = |category| program_output(id, category, lent.clone(), inbox.clone());
        if let Some(stderr) = adapter.child.stderr.take() {
            drain(stderr, adapter.tail.clone(), program("stderr"))?
        }
        if launch.transport != Transport::Stdio
            && let Some(stdout) = adapter.child.stdout.take()
        {
            drain(stdout, adapter.tail.clone(), program("stdout"))?
        }
        Ok(adapter)
    }
    pub(in crate::services::session) fn track(
        cmd: &mut Command,
        control: &Arc<Control>,
    ) -> io::Result<Self> {
        if control.cancel.load(Ordering::Acquire) {
            return Err(io::ErrorKind::Interrupted.into());
        }
        let child = process::spawn_process_group(cmd)?;
        let pid = child.id();
        let adapter = Self {
            child,
            control: control.clone(),
            tail: Default::default(),
            saved: Default::default(),
            released: false,
            lent: Default::default(),
        };
        let birth = process::started(pid);
        control
            .processes
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((pid, birth));
        if control.cancel.load(Ordering::Acquire) {
            return Err(io::ErrorKind::Interrupted.into());
        }
        Ok(adapter)
    }
    pub(in crate::services::session) fn dead(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(Some(_)))
    }
    pub(in crate::services::session) fn lost(&self) -> DebugError {
        // A pipe EOF and the last stderr chunk can reach different readers in either order.
        let began = Instant::now();
        while !self.drained() && began.elapsed() < Duration::from_millis(50) {
            thread::sleep(Duration::from_millis(2));
        }
        DebugError::Lost(
            self.tail
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .trim()
                .to_owned(),
        )
    }
    /// Whether everything it has printed is read: its output is closed.
    pub(in crate::services::session) fn drained(&self) -> bool {
        let closed = Arc::strong_count(&self.tail) == 1;
        // What the readers have sent before they let the tail go is seen from here on.
        fence(Ordering::Acquire);
        closed
    }
    pub(in crate::services::session) fn remember(&mut self) {
        if !self.dead() {
            self.saved.extend(descendants(self.child.id()))
        }
    }
}

pub(in crate::services::session) fn descendants(pid: u32) -> Vec<(u32, u64)> {
    from_snapshot(pid, &process::list())
}

pub(in crate::services::session) fn from_snapshot(
    pid: u32,
    snapshot: &[process::ProcessEntry],
) -> Vec<(u32, u64)> {
    // Use the exact birth timestamp checked by descendants, even if a PID is reused
    // between walking the process list and saving the result.
    let stamps = std::cell::RefCell::new(std::collections::HashMap::new());
    let pids = process::descendants(snapshot, pid, |id| {
        *stamps
            .borrow_mut()
            .entry(id)
            .or_insert_with(|| process::started(id))
    });
    let stamps = stamps.into_inner();
    pids.into_iter()
        .filter_map(|id| Some((id, (*stamps.get(&id)?)?)))
        .collect()
}
pub(in crate::services::session) fn reap(saved: impl IntoIterator<Item = (u32, u64)>) {
    for (pid, birth) in saved {
        if pid > 1 && process::started(pid) == Some(birth) {
            process::terminate(pid);
        }
    }
}

impl Drop for Adapter {
    fn drop(&mut self) {
        self.remember();
        let pid = self.child.id();
        self.control
            .processes
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|(p, _)| *p != pid);
        if self.released {
            return;
        }
        if !self.dead() {
            let _ = process::kill_process_group(&mut self.child);
        } else if cfg!(unix) && process::started(pid).is_none() {
            // The leader may have exited while members of its dedicated group survived.
            process::kill_group_of(pid);
        }
        reap(self.saved.drain());
        let _ = self.child.wait();
    }
}

fn spawn_error(e: io::Error) -> DebugError {
    DebugError::Spawn(e.to_string())
}
/// Tells the session what the program prints, in the words of an adapter that passes it on itself.
/// False — the words aren't the program's, or not yet.
fn program_output(
    peer: u64,
    category: &'static str,
    lent: Arc<AtomicBool>,
    inbox: SyncSender<Packet>,
) -> impl Fn(&str) -> bool + Send + 'static {
    let actor = thread::current();
    move |text| {
        if !lent.load(Ordering::Acquire) {
            return false;
        }
        let body = json!({"category": category, "output": text});
        let message = Some(json!({"type": "event", "event": "output", "body": body}));
        // After the end of the session nobody listens.
        let _ = inbox.send(Packet { peer, message });
        actor.unpark();
        true
    }
}

/// Keeps the last words of the adapter: they tell why it is lost. What `program` takes isn't among
/// them.
fn drain(
    mut pipe: impl Read + Send + 'static,
    tail: Arc<Mutex<String>>,
    program: impl Fn(&str) -> bool + Send + 'static,
) -> io::Result<()> {
    thread::Builder::new()
        .name("dap-log".into())
        .spawn(move || {
            let mut buffer = [0; 8192];
            let mut bytes = Vec::new();
            let mut open = true;
            while open {
                match pipe.read(&mut buffer) {
                    Ok(read) => {
                        bytes.extend_from_slice(&buffer[..read]);
                        open = read > 0;
                    }
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                    Err(_) => open = false,
                }
                let begun = match open {
                    true => bytes.split_off(whole(&bytes)),
                    false => Vec::new(),
                };
                let text = String::from_utf8_lossy(&bytes).into_owned();
                bytes = begun;
                if text.is_empty() || program(&text) {
                    continue;
                }
                let mut tail = tail.lock().unwrap_or_else(|e| e.into_inner());
                tail.push_str(&text);
                if tail.len() > 8192 {
                    let cut = tail.ceil_char_boundary(tail.len() - 8192);
                    tail.drain(..cut);
                }
            }
        })?;
    Ok(())
}

/// How much of `bytes` there is without a character that has only begun.
fn whole(bytes: &[u8]) -> usize {
    match std::str::from_utf8(bytes) {
        Err(error) if error.error_len().is_none() => error.valid_up_to(),
        _ => bytes.len(),
    }
}

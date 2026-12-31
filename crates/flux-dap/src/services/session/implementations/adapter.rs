use super::super::{Adapter, Control};
use crate::{
    api::*,
    services::wire::{Link, Packet},
};
use flux_platform::process::{self, Background};
use std::{
    io::{self, BufRead, BufReader, Read},
    net::{SocketAddr, TcpStream},
    process::{Command, Stdio},
    sync::{Arc, Mutex, atomic::Ordering, mpsc::SyncSender},
    thread,
    time::{Duration, Instant},
};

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
            Some(Self::spawn(launch, control).map_err(spawn_error)?)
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
                    if start.elapsed() > Duration::from_secs(10) {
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
        Ok((adapter, link))
    }
    fn spawn(launch: &DebugLaunch, control: &Arc<Control>) -> io::Result<Self> {
        let mut cmd = Command::new(&launch.program);
        cmd.background()
            .args(&launch.args)
            .current_dir(&launch.cwd)
            .envs(launch.env.iter().cloned())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut adapter = Self::track(&mut cmd, control)?;
        if let Some(stderr) = adapter.child.stderr.take() {
            drain(stderr, adapter.tail.clone())?
        }
        if launch.transport != Transport::Stdio
            && let Some(stdout) = adapter.child.stdout.take()
        {
            drain(stdout, adapter.tail.clone())?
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
        while Arc::strong_count(&self.tail) > 1 && began.elapsed() < Duration::from_millis(50) {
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
fn drain(pipe: impl Read + Send + 'static, tail: Arc<Mutex<String>>) -> io::Result<()> {
    thread::Builder::new()
        .name("dap-log".into())
        .spawn(move || {
            let mut reader = BufReader::new(pipe);
            let mut bytes = Vec::new();
            loop {
                bytes.clear();
                match reader.by_ref().take(8192).read_until(b'\n', &mut bytes) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        let mut tail = tail.lock().unwrap_or_else(|e| e.into_inner());
                        tail.push_str(&String::from_utf8_lossy(&bytes));
                        if tail.len() > 8192 {
                            let cut = tail.ceil_char_boundary(tail.len() - 8192);
                            tail.drain(..cut);
                        }
                    }
                }
            }
        })?;
    Ok(())
}

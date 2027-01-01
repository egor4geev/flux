use super::super::{Batch, Control, DebugSession, Order, Preparing, World};
use super::{adapter, lifecycle};
use crate::api::*;
use flux_platform::process;
use futures::channel::{
    mpsc::{Receiver, channel},
    oneshot,
};
use std::{
    sync::{Arc, atomic::Ordering, mpsc},
    thread,
    time::Instant,
};

impl DebugSession {
    /// Prepares and starts a session off the calling thread. The receiver ends with its final status.
    pub fn start(
        launch: impl FnOnce(&Preparing) -> Result<DebugLaunch, DebugError> + Send + 'static,
        breakpoints: Vec<Breakpoint>,
    ) -> Result<(Self, Receiver<Vec<DebugEvent>>), DebugError> {
        let control = Arc::new(Control::default());
        let (commands, rx) = mpsc::channel();
        let (tx, events) = channel(16);
        let handle = Self {
            commands,
            control: control.clone(),
        };
        thread::Builder::new()
            .name("flux-dap".into())
            .spawn(move || {
                let _ = control.actor.set(thread::current());
                let events = Batch {
                    tx,
                    events: vec![],
                    sent: Instant::now(),
                    bytes: 0,
                    dropped: false,
                    urgent: false,
                };
                let mut world = World {
                    control,
                    events,
                    points: breakpoints,
                    filters: None,
                    threads: Default::default(),
                    answers: Default::default(),
                    next: 0,
                    running: false,
                    stepping: None,
                    children: vec![],
                    paths: Default::default(),
                    page: None,
                    candidate: None,
                    names: Default::default(),
                };
                let status = guarded(|| {
                    let launch =
                        Preparing::prepare(launch, world.control.clone(), &mut world.events)?;
                    lifecycle::run(&launch, &mut world, rx)
                });
                world.events.finish(status);
            })
            .map_err(|e| DebugError::Spawn(e.to_string()))?;
        Ok((handle, events))
    }
    /// Queues a command. A second stop skips graceful shutdown.
    pub fn send(&self, command: DebugCommand) {
        if command == DebugCommand::Stop {
            if self.control.cancel.swap(true, Ordering::AcqRel) {
                self.control.force.store(true, Ordering::Release)
            }
        } else {
            let _ = self.commands.send(Order {
                command,
                reply: None,
            });
        }
        self.wake()
    }
    /// Reads the scopes of a frame or the parts of a value past the session's events, so that nothing
    /// changes for whoever follows them. No answer comes when the program has moved on; other
    /// commands have none.
    pub fn inspect(&self, command: DebugCommand) -> oneshot::Receiver<DebugEvent> {
        let (reply, answer) = oneshot::channel();
        if matches!(
            command,
            DebugCommand::Scopes(_) | DebugCommand::Variables { .. }
        ) {
            let _ = self.commands.send(Order {
                command,
                reply: Some(reply),
            });
            self.wake()
        }
        answer
    }
    fn wake(&self) {
        if let Some(actor) = self.control.actor.get() {
            actor.unpark()
        }
    }
    /// Immediately kills owned adapter trees on application exit, even after the handle was dropped.
    pub fn killer(&self) -> impl FnOnce() + Send + 'static + use<> {
        let control = self.control.clone();
        move || {
            control.cancel.store(true, Ordering::Release);
            control.force.store(true, Ordering::Release);
            if let Some(actor) = control.actor.get() {
                actor.unpark()
            }
            let owned = control
                .processes
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            for (pid, birth) in owned {
                if birth.is_some() && process::started(pid) == birth {
                    let saved = adapter::descendants(pid);
                    if process::started(pid) == birth {
                        process::kill_group_of(pid)
                    }
                    adapter::reap(saved);
                }
            }
        }
    }
}
impl Drop for DebugSession {
    fn drop(&mut self) {
        self.send(DebugCommand::Stop)
    }
}

fn guarded(run: impl FnOnce() -> Result<DebugStatus, DebugError>) -> DebugStatus {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(run))
        .unwrap_or_else(|_| Err(DebugError::Spawn("Debugger stopped unexpectedly".into())))
        .unwrap_or_else(DebugStatus::Failed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::session::Adapter;
    use flux_platform::process::Background;

    #[test]
    fn panicking_session_reaps_its_adapter_before_reporting_failure() {
        let control = Arc::new(Control::default());
        let mut pid = None;
        let result = guarded(|| {
            let mut command =
                std::process::Command::new(if cfg!(windows) { "python" } else { "python3" });
            command
                .background()
                .args(["-c", "import time; time.sleep(20)"]);
            let adapter = Adapter::track(&mut command, &control).unwrap();
            pid = Some(adapter.child.id());
            panic!("test");
        });
        assert!(matches!(result, DebugStatus::Failed(DebugError::Spawn(_))));
        assert!(!process::alive(pid.unwrap()));
        assert!(control.processes.lock().unwrap().is_empty());
    }
}

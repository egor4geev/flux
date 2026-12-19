use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use serde_json::{Map, Value};

use crate::api::events::Event;
use crate::api::types::CommandContext;
use crate::api::{InstanceConfig, InstanceRole, MessageKind, PluginMessage};
use crate::services::runtime::{Call, EventSender, Instance, run};

impl Instance {
    /// Starts the plugin's thread: compiles the component (or takes it from the cache),
    /// instantiates it and calls `activate`. Then [`MessageKind::Started`] comes, or
    /// [`MessageKind::Stopped`] if it couldn't.
    pub fn start(config: InstanceConfig) -> Instance {
        let id: Arc<str> = config.entry.id().into();
        let (calls, inbox) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let messages = config.messages.clone();
        let events = EventSender(calls.clone());
        let (alive, ended) = mpsc::channel::<()>();
        let name = match config.role {
            InstanceRole::Window(_) => format!("plugin {id}"),
            InstanceRole::Service => format!("plugin {id} service"),
        };
        let spawned = std::thread::Builder::new().name(name).spawn({
            let cancel = cancel.clone();
            move || {
                run(config, inbox, events, cancel);
                drop(alive);
            }
        });
        if let Err(err) = spawned {
            let _ = messages.unbounded_send(PluginMessage {
                plugin: id.clone(),
                kind: MessageKind::Stopped {
                    error: format!("Couldn't start a thread: {err}"),
                    details: String::new(),
                },
            });
        }
        Instance {
            id,
            calls,
            cancel,
            ended: std::sync::Mutex::new(ended),
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    /// Runs one of the plugin's commands: from where, and what it acts on.
    pub fn run_command(&self, command: &str, context: CommandContext) {
        let _ = self.calls.send(Call::Command(command.to_string(), context));
    }

    /// Delivers an event. Bursts of `editor-changed` and `selection-changed` of one document
    /// waiting in the queue are coalesced into one.
    pub fn send_event(&self, event: Event) {
        let _ = self.calls.send(Call::Event(Box::new(event)));
    }

    /// New values of the plugin's settings; the window sends `settings-changed` after them.
    pub fn set_settings(&self, settings: Map<String, Value>) {
        let _ = self.calls.send(Call::Settings(settings));
    }

    /// The window's project root changed; the window sends `project-changed` after it.
    pub fn set_project_root(&self, root: Option<PathBuf>) {
        let _ = self.calls.send(Call::Root(root));
    }

    /// Calls `deactivate` after the calls already queued, and ends the thread. From now on the
    /// window hears nothing from the instance: the calls it still makes (in `deactivate`, say)
    /// are dropped, and a stale `Started` or `Stopped` never comes — a new instance of the same
    /// plugin can start right away.
    pub fn stop(self) {}

    /// Stops the instance as [`Instance::stop`] does and waits up to `timeout` for `deactivate`
    /// to return and the thread to end (Flux quits: a service closes its connections and
    /// databases); true when it has.
    pub fn stop_and_wait(self, timeout: Duration) -> bool {
        self.cancel.store(true, Ordering::Relaxed);
        let _ = self.calls.send(Call::Stop);
        let ended = self.ended.lock().unwrap();
        matches!(
            ended.recv_timeout(timeout),
            Err(mpsc::RecvTimeoutError::Disconnected)
        )
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        let _ = self.calls.send(Call::Stop);
    }
}

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use serde_json::{Map, Value};

use crate::api::bindings::flux::plugin::notifications;
use crate::log::Level;
use crate::runtime::{EditorCall, EditorReply, HostCall, InstanceRole, MessageKind, PluginMessage};
use crate::services::host::instance_state::{HostState, no_answer};

/// How long the plugin waits for the window to answer about documents.
const EDITOR_TIMEOUT: Duration = Duration::from_secs(5);

/// The storage file in the plugin's folder.
const STORAGE: &str = "storage.json";

/// The first id of the service's notifications (API 0.5): they go to the windows, whose stores
/// map the plugin's ids — the service's never meet a window's instance's.
pub(crate) const SERVICE_IDS: u64 = 1 << 48;

impl HostState {
    /// A call for the window; dropped once the window has let the instance go (a document call
    /// then gets no reply at once). The service's calls go to the app, those it can carry out
    /// without a window ([`HostState::service_call`]).
    pub(crate) fn call(&self, call: HostCall) {
        if self.cancel.load(Ordering::Relaxed) {
            return;
        }
        let call = match self.role {
            InstanceRole::Service => match self.service_call(call) {
                Some(call) => call,
                None => return,
            },
            InstanceRole::Window(_) => call,
        };
        let _ = self.messages.unbounded_send(PluginMessage {
            plugin: self.id.clone(),
            kind: MessageKind::Call(call),
        });
    }

    pub(crate) fn next_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    pub(crate) fn warn(&self, message: &str) {
        self.log.write(Level::Warn, message);
        self.signal.logged();
    }

    /// Asks the window about documents and waits for the reply; none if the window is gone or
    /// doesn't answer in time.
    pub(in crate::services::host::instance_state) fn editor(
        &mut self,
        call: EditorCall,
    ) -> Option<EditorReply> {
        let (reply, answer) = std::sync::mpsc::channel();
        self.call(HostCall::Editor { call, reply });
        let started = Instant::now();
        let answer = answer.recv_timeout(EDITOR_TIMEOUT).ok();
        self.waited += started.elapsed();
        answer
    }

    pub(in crate::services::host::instance_state) fn done(
        &mut self,
        call: EditorCall,
    ) -> Result<(), String> {
        match self.editor(call) {
            Some(EditorReply::Done(result)) => result,
            _ => Err(no_answer()),
        }
    }

    /// Whether the manifest declares the command; warns about one it doesn't.
    pub(in crate::services::host::instance_state) fn known_command(
        &self,
        command: &str,
        what: &str,
    ) -> bool {
        let known = self.entry.manifest.command(command).is_some();
        if !known {
            self.warn(&format!(
                "{what}: the command \"{command}\" isn't in flux-plugin.toml"
            ));
        }
        known
    }

    /// Whether the manifest declares the tool window — or, for `<window>/<key>`, a window with
    /// tabs (API 0.5); warns about one it doesn't.
    pub(in crate::services::host::instance_state) fn known_window(
        &self,
        window: &str,
        what: &str,
    ) -> bool {
        let manifest = &self.entry.manifest;
        let known = match window.split_once('/') {
            Some((tabbed, key)) => {
                !key.is_empty() && manifest.tool_window(tabbed).is_some_and(|spec| spec.tabs)
            }
            None => manifest.tool_window(window).is_some(),
        };
        if !known {
            self.warn(&format!(
                "{what}: the tool window \"{window}\" isn't in flux-plugin.toml"
            ));
        }
        known
    }

    /// The notification without actions of commands the manifest doesn't declare.
    pub(in crate::services::host::instance_state) fn checked(
        &self,
        mut notification: notifications::Notification,
    ) -> notifications::Notification {
        notification
            .actions
            .retain(|action| self.known_command(&action.command, "a notification's action"));
        notification
    }

    pub(in crate::services::host::instance_state) fn storage(&mut self) -> &mut Map<String, Value> {
        let file = self.data_dir.join(STORAGE);
        self.storage.get_or_insert_with(|| {
            std::fs::read_to_string(&file)
                .ok()
                .and_then(|text| serde_json::from_str::<Value>(&text).ok())
                .and_then(|value| match value {
                    Value::Object(map) => Some(map),
                    _ => None,
                })
                .unwrap_or_default()
        })
    }

    /// Writes the storage through a temporary file: it is never left half-written.
    pub(in crate::services::host::instance_state) fn save_storage(&mut self) {
        let file = self.data_dir.join(STORAGE);
        let temp = self.data_dir.join(format!("{STORAGE}.tmp"));
        let text = serde_json::to_string_pretty(self.storage()).unwrap_or_default();
        let written = std::fs::write(&temp, text).and_then(|()| std::fs::rename(&temp, &file));
        if let Err(err) = written {
            let _ = std::fs::remove_file(&temp);
            self.warn(&format!("Couldn't save the storage: {err}"));
        }
    }
}

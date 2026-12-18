use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::api::bindings::flux::plugin::picker;
use crate::api::events::Event;
use crate::host::{HostState, no_answer};
use crate::manifest::ProjectAccess;
use crate::runtime::{HostCall, WindowCall, WindowReply};
use crate::services::host::window::missing;

/// How long the plugin waits for the window's reply.
const WINDOW_TIMEOUT: Duration = Duration::from_secs(10);

/// …to `agent.new-session`: starting an ACP session when `send = true` may take a moment.
const NEW_SESSION_TIMEOUT: Duration = Duration::from_secs(20);

impl HostState {
    /// Asks the window and waits for its reply; none if the window is gone or doesn't answer in
    /// time.
    pub(crate) fn window(&mut self, call: WindowCall) -> Option<WindowReply> {
        let timeout = match call {
            WindowCall::NewClaudeSession(_) => NEW_SESSION_TIMEOUT,
            _ => WINDOW_TIMEOUT,
        };
        let (reply, answer) = mpsc::channel();
        self.call(HostCall::Window { call, reply });
        let started = Instant::now();
        let answer = answer.recv_timeout(timeout).ok();
        self.waited += started.elapsed();
        answer
    }

    /// Tells the window without waiting for its reply.
    pub(crate) fn tell(&self, call: WindowCall) {
        let (reply, _) = mpsc::channel();
        self.call(HostCall::Window { call, reply });
    }

    pub(in crate::services::host::window) fn window_done(
        &mut self,
        call: WindowCall,
    ) -> Result<(), String> {
        match self.window(call) {
            Some(WindowReply::Done(result)) => result,
            _ => Err(no_answer()),
        }
    }

    /// The `project` permission (read or write): the project's content.
    pub(crate) fn require_project(&self) -> Result<(), String> {
        if self.entry.manifest.permissions.project == ProjectAccess::None {
            return Err(missing("read the project", "project = \"read\""));
        }
        Ok(())
    }

    pub(in crate::services::host::window) fn require_terminal(&self) -> Result<(), String> {
        if !self.entry.manifest.permissions.terminal {
            return Err(missing("use terminals", "terminal = true"));
        }
        Ok(())
    }

    /// `project = "write"`: changing the project — its Git repositories.
    fn require_project_write(&self) -> Result<(), String> {
        if self.entry.manifest.permissions.project != ProjectAccess::Write {
            return Err(missing("change the project", "project = \"write\""));
        }
        Ok(())
    }

    pub(in crate::services::host::window) fn require_claude(&self) -> Result<(), String> {
        if !self.entry.manifest.permissions.claude {
            return Err(missing("open agent sessions", "agent = true"));
        }
        Ok(())
    }

    /// A picker's anchor the manifest declares — a status bar item, a tool window; another is
    /// warned about and becomes the window's.
    pub(in crate::services::host::window) fn checked_anchor(
        &self,
        anchor: picker::PickerAnchor,
    ) -> picker::PickerAnchor {
        let manifest = &self.entry.manifest;
        let known = match &anchor {
            picker::PickerAnchor::Window => return anchor,
            picker::PickerAnchor::StatusItem(item) => {
                manifest.status_items.iter().any(|known| known.id == *item)
            }
            // A tab of a window with tabs (API 0.5) is `<window>/<key>`.
            picker::PickerAnchor::Element((window, _)) => match window.split_once('/') {
                Some((tabbed, key)) => {
                    !key.is_empty() && manifest.tool_window(tabbed).is_some_and(|spec| spec.tabs)
                }
                None => manifest.tool_window(window).is_some(),
            },
        };
        if known {
            return anchor;
        }
        let what = match &anchor {
            picker::PickerAnchor::StatusItem(item) => format!("the status bar item \"{item}\""),
            picker::PickerAnchor::Element((window, _)) => format!("the tool window \"{window}\""),
            picker::PickerAnchor::Window => unreachable!(),
        };
        self.warn(&format!(
            "picker.open: {what} isn't in flux-plugin.toml; the picker opens under the title bar"
        ));
        picker::PickerAnchor::Window
    }

    /// A Git operation the window does in the background (`new-branch`, `checkout`): its id now,
    /// the end as `git-done` — at once when the permissions don't allow it.
    pub(in crate::services::host::window) fn git_operation(
        &mut self,
        call: impl FnOnce(u64) -> WindowCall,
    ) -> u64 {
        let id = self.next_id();
        match self.require_project_write() {
            Ok(()) => self.tell(call(id)),
            Err(err) => {
                self.warn(&err);
                self.events.send(Event::GitDone((id, Err(err))));
            }
        }
        id
    }
}

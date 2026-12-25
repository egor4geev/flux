//! Coding agent sessions the plugin opens with its context (API 0.7, the manifest's `agent` or
//! `claude` permission): a task or chat to discuss — attached, the field takes the keyboard — or
//! to plan — plan mode, the request sent at once. [`Session::agent`] optionally selects a specific
//! agent by id (`"claude"`, `"gemini"`, …); otherwise Flux uses the user's default agent.
//!
//! ```ignore
//! let session = agent::session()
//!     .agent("gemini")
//!     .title(&format!("{key}: {summary}"))
//!     .attach(&key, &task_markdown)
//!     .prompt(&tr("Study the task and the code, and propose a plan"))
//!     .send()
//!     .plan_mode()
//!     .start()?;
//! ```

pub use crate::host::agent::{Attachment, OpenChat, SessionSpec};

use crate::host::agent as raw;

/// A session being built: [`session`], then the methods, then [`Session::start`].
#[derive(Debug, Clone)]
pub struct Session(SessionSpec);

pub fn session() -> Session {
    Session(SessionSpec {
        agent: None,
        title: None,
        attachments: Vec::new(),
        prompt: None,
        send: false,
        plan_mode: false,
    })
}

impl Session {
    /// Picks a specific agent by id (`"claude"`, `"gemini"`, …); omit for the default agent.
    pub fn agent(mut self, agent_id: &str) -> Self {
        let trimmed = agent_id.trim();
        self.0.agent = (!trimmed.is_empty()).then(|| trimmed.to_string());
        self
    }

    /// The session's title: "TRACK-142: Fix the sign-in".
    pub fn title(mut self, title: &str) -> Self {
        self.0.title = Some(title.to_string());
        self
    }

    /// Something the session gets with the first message: a chip with `label`, the `markdown`
    /// in the message.
    pub fn attach(mut self, label: &str, markdown: &str) -> Self {
        self.0.attachments.push(Attachment {
            label: label.to_string(),
            markdown: markdown.to_string(),
        });
        self
    }

    /// The first message: in the field, or sent ([`Session::send`]).
    pub fn prompt(mut self, prompt: &str) -> Self {
        self.0.prompt = Some(prompt.to_string());
        self
    }

    /// Sends the prompt with the attachments at once.
    pub fn send(mut self) -> Self {
        self.0.send = true;
        self
    }

    /// Plan mode: the agent studies and proposes a plan before editing.
    pub fn plan_mode(mut self) -> Self {
        self.0.plan_mode = true;
        self
    }

    /// Opens the session: its id; fails when no agent is enabled, the chosen agent isn't
    /// installed/signed in, or the manifest lacks `agent = true` / `claude = true`.
    pub fn start(&self) -> Result<String, String> {
        raw::new_session(&self.0)
    }

    /// What it would open.
    pub fn spec(&self) -> &SessionSpec {
        &self.0
    }
}

/// The chats open in this window (API 0.12), in the order of their tabs: their titles, never their
/// texts. Empty without the `agent` permission.
pub fn open_chats() -> Vec<OpenChat> {
    raw::open_chats()
}

/// Puts `text` at the end of a chat's field and brings the chat forward (API 0.12); the user reads
/// it, edits it and sends it themselves. Fails when the chat is closed already, or without the
/// `agent` permission.
pub fn add_to_draft(chat: &str, text: &str) -> Result<(), String> {
    raw::add_to_draft(chat, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_a_session() {
        let plan = session()
            .agent("gemini")
            .title("TRACK-1: Fix")
            .attach("TRACK-1", "# Fix")
            .prompt("Plan it")
            .send()
            .plan_mode();
        let spec = plan.spec();
        assert_eq!(spec.agent.as_deref(), Some("gemini"));
        assert_eq!(spec.title.as_deref(), Some("TRACK-1: Fix"));
        assert_eq!(spec.attachments[0].label, "TRACK-1");
        assert!(spec.send && spec.plan_mode);
        let discuss = session().attach("TRACK-1", "# Fix");
        assert!(discuss.spec().agent.is_none());
        assert!(!discuss.spec().send && discuss.spec().prompt.is_none());
    }
}

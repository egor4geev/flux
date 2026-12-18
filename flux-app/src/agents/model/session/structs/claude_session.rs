use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;

use flux_agent::{AgentConnection, AgentFactory, EntryId, Session, SessionStartOptions};
use gpui::{App, Subscription, Task};

use crate::agents::api::SessionDraft;
use crate::agents::model::session::{
    History, RegionWait, Restart, SessionOrigin, ShellRun, TitleState,
};
use crate::plugins::tools::SessionTools;

pub struct ClaudeSession {
    pub(in crate::agents::model::session) factory: Arc<dyn AgentFactory>,
    pub(in crate::agents::model::session) origin: SessionOrigin,
    /// Set whenever the current automated flow turn invokes a foreign-text tool or web fetch.
    pub(in crate::agents::model::session) turn_read_foreign_text: bool,
    pub(in crate::agents::model::session) model: Session,
    pub(in crate::agents::model::session) options: SessionStartOptions,
    pub(in crate::agents::model::session) connection: Option<Box<dyn AgentConnection>>,
    pub(in crate::agents::model::session) _pump: Option<Task<()>>,
    /// The tools of the window's plugins (API 0.5): those the server lists, their calls, how
    /// their steps look.
    pub(in crate::agents::model::session) plugin_tools: SessionTools,
    /// A plugin that stops ends its calls.
    pub(in crate::agents::model::session) _plugin_events: Option<Subscription>,
    /// Whether the conversation is in memory, on disk only, or being read.
    pub(in crate::agents::model::session) history: History,
    pub(in crate::agents::model::session) _load: Option<Task<()>>,
    /// `!` commands, running or ended and not handed to the agent yet.
    pub(in crate::agents::model::session) shells: HashMap<EntryId, ShellRun>,
    /// Ended `!` commands whose records wait for the agent to be idle, in the order they ended.
    pub(in crate::agents::model::session) held: Vec<EntryId>,
    /// Redraws the chat each second while a `!` command runs.
    pub(in crate::agents::model::session) shell_ticker: Option<Task<()>>,
    /// An edited message waits for the old process to end; its remaining events are ignored.
    pub(in crate::agents::model::session) restart: Option<Restart>,
    /// What the message field starts with (a plugin's session with its context).
    pub(in crate::agents::model::session) draft: Option<SessionDraft>,
    /// A redraw of the conversation waits for the next animation tick ([`Self::emit`]).
    pub(in crate::agents::model::session) redraw_pending: bool,
    /// What waits for the country check.
    pub(in crate::agents::model::session) region_wait: RegionWait,
    /// A block of the country check kills the backend process.
    pub(in crate::agents::model::session) _region: Option<Subscription>,
    /// The agent's own default model (e.g. `currentModelId` from `session/new`), cached from a
    /// fresh session for drafts when Settings → Agents leaves the model on default.
    pub(in crate::agents::model::session) default_model: Option<String>,
    /// Flux-side title ownership (custom titles for agents without native rename, pending renames
    /// queued before handshake).
    pub(in crate::agents::model::session) titles: TitleState,
    /// A workflow builder chat (`flows::view::builder_chat`): sandboxed like a flow session, but
    /// the user writes into it.
    pub(in crate::agents::model::session) builder: bool,
    /// Context the agent reads in front of the user's next message, never shown in the chat
    /// (the builder: the workflow as the canvas has it now, when the user changed it).
    pub(in crate::agents::model::session) hidden_context: Option<HiddenContext>,
    /// A flow step's saved conversation, only to be read ([`Self::flow_history`]): its backend
    /// never starts.
    pub(in crate::agents::model::session) history_only: bool,
    /// The saved conversation couldn't be read (gone, or never written).
    pub(in crate::agents::model::session) history_failed: bool,
    /// A chat drew the conversation since its last read began ([`Self::note_drawn`]): a read for
    /// the commit panel's lists doesn't let a chat on screen go ([`Self::read_for_lists`]).
    pub(in crate::agents::model::session) drawn: Cell<bool>,
}

/// Gives the text the agent reads in front of the user's message, or nothing.
pub(crate) type HiddenContext = std::rc::Rc<dyn Fn(&App) -> Option<String>>;

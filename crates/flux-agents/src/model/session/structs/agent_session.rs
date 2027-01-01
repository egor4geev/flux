use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;

use flux_agent::{AgentConnection, AgentFactory, EntryId, Session, SessionStartOptions};
use gpui::{App, Subscription, Task};

use crate::api::{SessionDraft, SessionToolHost};
use crate::model::mailbox::TurnInitiator;
use crate::model::session::{
    History, InterruptedBy, RegionWait, Restart, SessionOrigin, ShellRun, Stopping, Taint,
    TitleState, ToolApprovals,
};

pub struct AgentSession {
    pub(in crate::model::session) launch: crate::model::session::SubagentLaunch,
    pub(in crate::model::session) factory: Arc<dyn AgentFactory>,
    pub(in crate::model::session) origin: SessionOrigin,
    /// Set whenever the current automated flow turn invokes a foreign-text tool or web fetch.
    pub(in crate::model::session) turn_read_foreign_text: bool,
    /// Who initiated the current or most recent turn (controls subagent reply routing).
    pub(in crate::model::session) turn_initiator: TurnInitiator,
    /// Who asked to stop the current turn, if anyone did.
    pub(in crate::model::session) interrupted_by: Option<InterruptedBy>,
    /// The Stop under way and the messages written since.
    pub(in crate::model::session) stopping: Stopping,
    /// Set when a parent-initiated mailbox envelope is sent; consumed once when the turn ends.
    pub(in crate::model::session) pending_parent_reply: bool,
    /// The number of the latest message from another agent. An answer put off for one of them
    /// never takes the next one's place.
    pub(in crate::model::session) mail_number: u64,
    pub(in crate::model::session) denied_child_tool: Option<String>,
    pub(in crate::model::session) retried_child: bool,
    pub(in crate::model::session) model: Session,
    pub(in crate::model::session) options: SessionStartOptions,
    pub(in crate::model::session) connection: Option<Box<dyn AgentConnection>>,
    pub(in crate::model::session) _pump: Option<Task<()>>,
    /// The tools of the window's plugins (API 0.5): those the server lists, their calls, how
    /// their steps look.
    pub(in crate::model::session) plugin_tools: Box<dyn SessionToolHost>,
    /// At most one photo waiting for this chat's explicit, one-time approval.
    pub(in crate::model::session) remote_photo: Option<crate::model::session::RemotePhoto>,
    /// What the user is asked before Flux's own tools run or evaluate something here.
    pub(in crate::model::session) approvals: ToolApprovals,
    /// Text of other people in the conversation closes those tools.
    pub(in crate::model::session) taint: Taint,
    /// A plugin that stops ends its calls.
    pub(in crate::model::session) _plugin_events: Option<Subscription>,
    /// Whether the conversation is in memory, on disk only, or being read.
    pub(in crate::model::session) history: History,
    pub(in crate::model::session) _load: Option<Task<()>>,
    /// `!` commands, running or ended and not handed to the agent yet.
    pub(in crate::model::session) shells: HashMap<EntryId, ShellRun>,
    /// Ended `!` commands whose records wait for the agent to be idle, in the order they ended.
    pub(in crate::model::session) held: Vec<EntryId>,
    /// Redraws the chat each second while a `!` command runs.
    pub(in crate::model::session) shell_ticker: Option<Task<()>>,
    /// An edited message waits for the old process to end; its remaining events are ignored.
    pub(in crate::model::session) restart: Option<Restart>,
    /// What the message field starts with (a plugin's session with its context).
    pub(in crate::model::session) draft: Option<SessionDraft>,
    /// A redraw of the conversation waits for the next animation tick ([`Self::emit`]).
    pub(in crate::model::session) redraw_pending: bool,
    /// What waits for the country check.
    pub(in crate::model::session) region_wait: RegionWait,
    /// A block of the country check kills the backend process.
    pub(in crate::model::session) _region: Option<Subscription>,
    /// The agent's own default model (e.g. `currentModelId` from `session/new`), cached from a
    /// fresh session for drafts when Settings → Agents leaves the model on default.
    pub(in crate::model::session) default_model: Option<String>,
    /// Flux-side title ownership (custom titles for agents without native rename, pending renames
    /// queued before handshake).
    pub(in crate::model::session) titles: TitleState,
    /// A workflow builder chat (`flows::view::builder_chat`): sandboxed like a flow session, but
    /// the user writes into it.
    pub(in crate::model::session) builder: bool,
    /// Context the agent reads in front of the user's next message, never shown in the chat
    /// (the builder: the workflow as the canvas has it now, when the user changed it).
    pub(in crate::model::session) hidden_context: Option<HiddenContext>,
    /// A flow step's saved conversation, only to be read ([`Self::flow_history`]): its backend
    /// never starts.
    pub(in crate::model::session) history_only: bool,
    /// The saved conversation couldn't be read (gone, or never written).
    pub(in crate::model::session) history_failed: bool,
    /// It couldn't because the agent has nothing under its id.
    pub(in crate::model::session) nothing_saved: bool,
    /// A chat drew the conversation since its last read began ([`Self::note_drawn`]): a read for
    /// the commit panel's lists doesn't let a chat on screen go ([`Self::read_for_lists`]).
    pub(in crate::model::session) drawn: Cell<bool>,
    /// Chat-local board state (pages, placement, unread news, split ratios; parts 1.3 & 1.6).
    pub(in crate::model::session) board: flux_board::Deck,
}

/// Gives the text the agent reads in front of the user's message, or nothing.
pub type HiddenContext = std::rc::Rc<dyn Fn(&App) -> Option<String>>;

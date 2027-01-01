use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Instant, SystemTime};

use flux_agent::{AgentFactory, ModelOption, SavedSession};
use gpui::{Entity, EntityId, Subscription, Task};

use crate::api::{AgentPluginHost, LiveRun};
use crate::history::{ConsoleState, OpenSessions};
use crate::model::mailbox::MailboxBook;
use crate::model::store::{AgentRuntimeState, CliState, FolderState};
use crate::session::AgentSession;

pub struct AgentStore {
    pub(in crate::model::store) factory: Arc<dyn AgentFactory>,
    pub(in crate::model::store) root: Option<PathBuf>,
    pub(in crate::model::store) cli: CliState,
    /// Per-agent runtime probe state (CLI readiness, account, tier, models, modes, efforts).
    pub(in crate::model::store) agent_states: HashMap<String, AgentRuntimeState>,
    /// Models discovered during [`AgentFactory::probe`] for the default agent.
    pub(in crate::model::store) probed_models: Vec<ModelOption>,
    pub(in crate::model::store) _limits_fetches: HashMap<String, Task<()>>,
    pub(in crate::model::store) sessions: Vec<Entity<AgentSession>>,
    /// The subscription's limits changed (a session of any window reported them, the CLI was
    /// asked): the window shows them.
    pub(in crate::model::store) _limits: Subscription,
    /// Region check updates: once an agent becomes allowed, fetch its limits right away.
    pub(in crate::model::store) _region: Option<Subscription>,
    /// Periodic timer refreshing stale or reset-expired subscription limits.
    pub(in crate::model::store) _limits_timer: Option<Task<()>>,
    /// Agent IDs whose live or standalone `fetch_limits` request is currently in flight.
    pub(in crate::model::store) limits_in_flight: HashSet<String>,
    /// Sessions that worked since they were last idle: their idle is the end of the work.
    pub(in crate::model::store) busy: HashSet<EntityId>,
    pub(in crate::model::store) _agent_checks: HashMap<String, Task<()>>,
    /// The agents' catalogs being listed for this window's drafts ([`Self::offer_catalog`]).
    pub(in crate::model::store) _catalogs: HashMap<String, Task<()>>,
    /// Polls the sign-in while login runs in a terminal.
    pub(in crate::model::store) _sign_in: Option<Task<()>>,
    pub(in crate::model::store) subscriptions: Vec<(Entity<AgentSession>, Subscription)>,
    /// The sessions the root had open when it last closed that haven't come back yet: each agent
    /// brings back its own once it is ready, and until then (turned off, not ready, its listing
    /// failed) they stay in what is saved for the root. `None` until read for the root.
    pub(in crate::model::store) pending_open: Option<OpenSessions>,
    /// The agents whose transcripts are being listed to bring their sessions back.
    pub(in crate::model::store) _restores: HashMap<String, Task<()>>,
    /// What was last saved for the root: an unchanged state isn't written again.
    pub(in crate::model::store) saved_open: Option<OpenSessions>,
    /// The ids of the sessions closed in this window, by what they were known as while open: a
    /// notification about one still leads to it.
    pub(in crate::model::store) closed: HashMap<EntityId, String>,
    /// When each session last finished its work: "Done · 2 min ago" in its status tooltip.
    pub(in crate::model::store) finished: HashMap<EntityId, Instant>,
    /// Redraws the window each second while a session works: the clocks on the sessions' badges.
    pub(in crate::model::store) _ticker: Option<Task<()>>,
    // --- The console (part «Пульт Claude» / «Агенты») ---
    /// "Now" by CLI id: the sessions of the console that may be unloaded (live ones are found by
    /// their entities). The latest first.
    pub(in crate::model::store) console_ids: Vec<String>,
    /// The archive: out of "Now", still in the history.
    pub(in crate::model::store) archived: Vec<String>,
    /// Remembered agent ID for persisted console sessions.
    pub(in crate::model::store) console_agents: BTreeMap<String, String>,
    /// Sessions that finished their work out of sight: "Done" until their chat is shown.
    pub(in crate::model::store) unseen: HashSet<EntityId>,
    /// What the agents run and debug in the window, by their sessions.
    pub(in crate::model::store) live_runs: HashMap<EntityId, Vec<LiveRun>>,
    /// When each live session last finished a turn in this window.
    pub(in crate::model::store) worked: HashMap<EntityId, SystemTime>,
    /// Sessions just unloaded, until the saved list has them.
    pub(in crate::model::store) placeholders: HashMap<String, SavedSession>,
    /// The root's saved sessions (`None` until first read).
    pub(in crate::model::store) saved: Option<Vec<SavedSession>>,
    pub(in crate::model::store) _saved: Option<Task<()>>,
    /// The console as last written for the root: `None` until it was read.
    pub(in crate::model::store) saved_console: Option<ConsoleState>,
    /// User-created chat folders and level-2 subagent parent bindings for this project.
    pub(in crate::model::store) folders: FolderState,
    /// Per-session inter-agent mailbox queues and loop-protection state.
    pub(in crate::model::store) mailboxes: MailboxBook,
    /// The window's plugins: the tools of those running join each new session's MCP server
    /// (API 0.5).
    pub(in crate::model::store) plugins: Option<Rc<dyn AgentPluginHost>>,
}

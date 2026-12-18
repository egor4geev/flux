use std::collections::HashMap;
use std::sync::mpsc::Sender;

use flux_plugin::claude_remote::{
    AgentInfo, Limits, NewSession, RegionState, RemoteReply, RemoteSession,
};
use gpui::{EntityId, Subscription, Task};

use crate::agents::services::hub::{FollowedStore, Watched};

pub(in crate::agents::services::hub) type LimitsProbe =
    (Task<()>, Vec<Sender<Result<Limits, String>>>);

pub(crate) struct ClaudeHub {
    pub(in crate::agents::services::hub) stores: Vec<FollowedStore>,
    /// The sessions followed, by entity.
    pub(in crate::agents::services::hub) sessions: HashMap<EntityId, Watched>,
    /// What was last posted of each session, by its id, with the store it is in: a change posts it
    /// again, a session no store lists any more is gone.
    pub(in crate::agents::services::hub) posted: HashMap<String, (EntityId, RemoteSession)>,
    /// The limits last posted, per agent id.
    pub(in crate::agents::services::hub) limits: HashMap<String, Limits>,
    /// In-flight limits probes, per agent id.
    pub(in crate::agents::services::hub) probes: HashMap<String, LimitsProbe>,
    /// New sessions waiting for their window's agent check (a window just opened).
    pub(in crate::agents::services::hub) pending_new:
        Vec<(EntityId, String, NewSession, Sender<RemoteReply>)>,
    /// The country check as last posted, per agent id.
    pub(in crate::agents::services::hub) regions: HashMap<String, RegionState>,
    /// Snapshot of `agents.list-agents()` last broadcast to plugins.
    pub(in crate::agents::services::hub) agents_snapshot: Vec<AgentInfo>,
    pub(in crate::agents::services::hub) _region: Option<Subscription>,
    /// New limits (a session of any window, the probe): the plugins hear them.
    pub(in crate::agents::services::hub) _limits: Subscription,
    /// Settings changes (`agents.default`, enabled flags): plugins hear `agents-changed`.
    pub(in crate::agents::services::hub) _settings: Subscription,
}

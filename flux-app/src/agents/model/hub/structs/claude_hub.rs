use std::collections::HashMap;
use std::sync::mpsc::Sender;

use flux_plugin::claude_remote::{
    AgentInfo, Limits, NewSession, RegionState, RemoteReply, RemoteSession,
};
use gpui::{EntityId, Subscription, Task};

use crate::agents::model::hub::{FollowedStore, Watched};

pub(in crate::agents::model::hub) type LimitsProbe =
    (Task<()>, Vec<Sender<Result<Limits, String>>>);

pub(in crate::agents::model::hub) struct ClaudeHub {
    pub(in crate::agents::model::hub) stores: Vec<FollowedStore>,
    /// The sessions followed, by entity.
    pub(in crate::agents::model::hub) sessions: HashMap<EntityId, Watched>,
    /// What was last posted of each session, by its id, with the store it is in: a change posts it
    /// again, a session no store lists any more is gone.
    pub(in crate::agents::model::hub) posted: HashMap<String, (EntityId, RemoteSession)>,
    /// The limits last posted, per agent id.
    pub(in crate::agents::model::hub) limits: HashMap<String, Limits>,
    /// In-flight limits probes, per agent id.
    pub(in crate::agents::model::hub) probes: HashMap<String, LimitsProbe>,
    /// New sessions waiting for their window's agent check (a window just opened).
    pub(in crate::agents::model::hub) pending_new:
        Vec<(EntityId, String, NewSession, Sender<RemoteReply>)>,
    /// The country check as last posted, per agent id.
    pub(in crate::agents::model::hub) regions: HashMap<String, RegionState>,
    /// Snapshot of `agents.list-agents()` last broadcast to plugins.
    pub(in crate::agents::model::hub) agents_snapshot: Vec<AgentInfo>,
    pub(in crate::agents::model::hub) _region: Option<Subscription>,
    /// New limits (a session of any window, the probe): the plugins hear them.
    pub(in crate::agents::model::hub) _limits: Subscription,
    /// Settings changes (`agents.default`, enabled flags): plugins hear `agents-changed`.
    pub(in crate::agents::model::hub) _settings: Subscription,
}

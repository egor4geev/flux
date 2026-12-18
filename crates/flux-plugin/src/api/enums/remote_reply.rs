//! The app's reply to a [`RemoteCall`].

use crate::api::{
    AgentRegion, Limits, RegionState, RemoteProject, RemoteSession, RollbackCheck, SystemState,
    TranscriptItem,
};

/// The app's reply to a [`RemoteCall`].
///
/// [`RemoteCall`]: crate::api::RemoteCall
#[derive(Debug, Clone, PartialEq)]
pub enum RemoteReply {
    Done,
    /// Why the call failed, for the plugin's log and its user: "No such session".
    Failed(String),
    Sessions(Vec<RemoteSession>),
    Transcript(Vec<TranscriptItem>),
    /// A session's id.
    Session(String),
    Text(String),
    Rollback(RollbackCheck),
    Limits(Limits),
    AllLimits(Vec<Limits>),
    Region(RegionState),
    AllRegions(Vec<AgentRegion>),
    Projects(Vec<RemoteProject>),
    System(SystemState),
}

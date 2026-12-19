use std::collections::{HashMap, HashSet};
use std::time::Instant;

use flux_agent::EntryId;
use flux_plugin::claude_remote::{RemoteRequest, RemoteSteps};
use gpui::{EntityId, Subscription, Task, WeakEntity};

use crate::agents::model::hub::PostedText;
use crate::agents::session::ClaudeSession;

/// A session the hub follows.
pub(in crate::agents::model::hub) struct Watched {
    pub(in crate::agents::model::hub) session: WeakEntity<ClaudeSession>,
    pub(in crate::agents::model::hub) store: EntityId,
    pub(in crate::agents::model::hub) _subscription: Subscription,
    /// Claude's message last posted (or there when the session came: not news).
    pub(in crate::agents::model::hub) text: Option<PostedText>,
    /// The group of steps last posted, and the entry it starts at.
    pub(in crate::agents::model::hub) steps: Option<(EntryId, RemoteSteps)>,
    /// What the session had before the hub saw it isn't news: set once its transcript is read.
    pub(in crate::agents::model::hub) baseline: bool,
    /// The session's reads of its transcript as of the last post: a new read (the conversation
    /// let go out of sight, then shown) renumbers the entries — nothing in it is news either.
    pub(in crate::agents::model::hub) loads: u32,
    /// A post of the text and steps waits for the pace.
    pub(in crate::agents::model::hub) pace: Option<Task<()>>,
    pub(in crate::agents::model::hub) streamed: Option<Instant>,
    /// The session's request as last made: an edit's diff isn't worked out again.
    pub(in crate::agents::model::hub) request: Option<RemoteRequest>,
    /// The plugins' numbers of the entries posted (messages, the first steps of groups).
    pub(in crate::agents::model::hub) numbers: HashMap<EntryId, u64>,
    /// Completed image-generation entries already posted (or present at baseline) so resumed
    /// sessions never re-send historical images to remote watchers.
    pub(in crate::agents::model::hub) posted_images: HashSet<EntryId>,
}

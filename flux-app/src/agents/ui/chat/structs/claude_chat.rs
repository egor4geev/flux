use gpui::{Entity, FocusHandle, Subscription, Task};

use crate::agents::agent_view::AgentView;
use crate::agents::cards::CardsState;
use crate::agents::composer::Composer;
use crate::agents::search::{ChatSearch, SearchSlide};
use crate::agents::session::ClaudeSession;
use crate::agents::transcript::TranscriptState;
use crate::base::region_guard::Refusal;

pub struct ClaudeChat {
    pub(in crate::agents::ui::chat) session: Entity<ClaudeSession>,
    pub(crate) transcript: TranscriptState,
    pub(crate) cards: CardsState,
    pub(in crate::agents::ui::chat) composer: Entity<Composer>,
    /// The field of a subagent's view (made the first time one is opened): its own draft, the
    /// message goes to Claude for the agent ([`crate::agents::composer::AgentTarget`]).
    pub(crate) agent_composer: Option<Entity<Composer>>,
    pub(crate) focus_handle: FocusHandle,
    /// Subagents in sight, one per level (`agents::agent_view`, part 10.2); empty — the session's
    /// conversation.
    pub(crate) agents: Vec<AgentView>,
    /// The search (⌘F) while its bar is open (`agents::search`, part 10.2).
    pub(crate) search: Option<ChatSearch>,
    /// The search bar sliding in and out.
    pub(crate) search_slide: SearchSlide,
    /// Redraws the chat each second while Claude works.
    pub(in crate::agents::ui::chat) ticker: Option<Task<()>>,
    /// A resumed session without a process: it starts when the chat is first drawn.
    pub(in crate::agents::ui::chat) start_in_sight: bool,
    /// An automation's session: read-only, so the chat has no message field.
    pub(in crate::agents::ui::chat) view_only: bool,
    /// Why the country check blocks Claude, kept while the country is checked again after the
    /// block: the last note of the block in the conversation is live meanwhile.
    pub(in crate::agents::ui::chat) region_refusal: Option<Refusal>,
    /// Watches, while the conversation is in memory, whether the chat is in sight: out of it
    /// for [`crate::agents::session::UNLOAD_AFTER`], the conversation goes ([`Self::unload`]).
    pub(in crate::agents::ui::chat) sight_watch: Option<Task<()>>,
    /// Since when the chat in sight shows "Loading…" (a scenario's timing of a read).
    #[cfg(feature = "scenario")]
    pub(in crate::agents::ui::chat) loading_since: Option<std::time::Instant>,
    pub(in crate::agents::ui::chat) _subscriptions: Vec<Subscription>,
}

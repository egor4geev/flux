use gpui::{Entity, FocusHandle, Subscription, Task};

use crate::agent_view::AgentView;
use crate::cards::CardsState;
use crate::composer::Composer;
use crate::progress::ProgressBarState;
use crate::search::{ChatSearch, SearchSlide};
use crate::session::AgentSession;
use crate::transcript::TranscriptState;
use flux_base::region_guard::Refusal;

pub struct AgentChat {
    pub(in crate::ui::chat) store: Option<Entity<crate::AgentStore>>,
    pub(in crate::ui::chat) session: Entity<AgentSession>,
    pub(crate) transcript: TranscriptState,
    pub(crate) cards: CardsState,
    /// Progress strip docked above the composer (steps, active question, board attention).
    pub(crate) progress: ProgressBarState,
    /// Per-chat board view state (stage geometry, menu, resize/stretch/fling gestures, snapshot).
    pub(crate) board: flux_board::BoardViewState,
    /// Single-line input for the active board annotation popover (allocated lazily on first mark).
    pub(in crate::ui::chat) annotation_input: Option<Entity<flux_base::input::TextInput>>,
    pub(in crate::ui::chat) composer: Entity<Composer>,
    /// The field of a subagent's view (made the first time one is opened): its own draft, the
    /// message goes to Claude for the agent ([`crate::composer::AgentTarget`]).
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
    pub(in crate::ui::chat) ticker: Option<Task<()>>,
    /// A resumed session without a process: it starts when the chat is first drawn.
    pub(in crate::ui::chat) start_in_sight: bool,
    /// An automation's session: read-only, so the chat has no message field.
    pub(in crate::ui::chat) view_only: bool,
    /// Why the country check blocks Claude, kept while the country is checked again after the
    /// block: the last note of the block in the conversation is live meanwhile.
    pub(in crate::ui::chat) region_refusal: Option<Refusal>,
    /// Watches, while the conversation is in memory, whether the chat is in sight: out of it
    /// for [`crate::session::UNLOAD_AFTER`], the conversation goes ([`Self::unload`]).
    pub(in crate::ui::chat) sight_watch: Option<Task<()>>,
    /// Since when the chat in sight shows "Loading…" (a scenario's timing of a read).
    #[cfg(feature = "scenario")]
    pub(in crate::ui::chat) loading_since: Option<std::time::Instant>,
    pub(in crate::ui::chat) _subscriptions: Vec<Subscription>,
}

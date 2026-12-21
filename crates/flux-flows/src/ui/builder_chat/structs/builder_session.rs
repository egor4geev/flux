use std::cell::RefCell;
use std::rc::Rc;

use flux_agent::EntryId;
use gpui::{Entity, Subscription, Task};

use crate::ui::builder_chat::BuilderLink;
use crate::view::ai_builder::AgentModelChoices;
use flux_agents::chat::ClaudeChat;
use flux_agents::session::ClaudeSession;

/// One builder chat.
pub(in crate::ui) struct BuilderChat {
    pub chat: Entity<ClaudeChat>,
    pub session: Entity<ClaudeSession>,
    pub agent_name: String,
    pub link: Rc<RefCell<BuilderLink>>,
    pub(in crate::ui::builder_chat) agent_models: Vec<AgentModelChoices>,
    /// Entries up to this id are looked at for proposals.
    pub(in crate::ui::builder_chat) handled_upto: Option<EntryId>,
    /// Automatic reports of a failed version since the last one that applied.
    pub(in crate::ui::builder_chat) auto_retries: u8,
    pub(in crate::ui::builder_chat) idle_close: Option<Task<()>>,
    pub(in crate::ui::builder_chat) _subscriptions: Vec<Subscription>,
}
